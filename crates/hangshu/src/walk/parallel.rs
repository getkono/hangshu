use std::{
    fs::File,
    io::{self, Read},
    path::{Path, PathBuf},
    sync::{
        Mutex,
        atomic::{AtomicUsize, Ordering},
    },
};

use ignore::{WalkBuilder, WalkState, overrides::OverrideBuilder};

use super::Walk;
use crate::{Counter, Counts, FileReport, Roles, Skip, role::Attributes};

/// Many files, counted together.
#[derive(Debug, Default)]
pub struct TreeReport {
    /// Every counted file, by path.
    pub files: Vec<FileReport>,
    /// Every file or directory that was not counted, by path, and why.
    pub skipped: Vec<(PathBuf, Skip)>,
}

impl TreeReport {
    /// All files together.
    pub fn counts(&self) -> Counts {
        self.files.iter().map(FileReport::counts).sum()
    }

    fn finish(mut self, attributes: Attributes) -> Self {
        let modules: std::collections::HashSet<_> =
            self.files.iter_mut().flat_map(|file| std::mem::take(&mut file.test_modules)).collect();
        for file in &mut self.files {
            let declared = |path: &Path| path.ancestors().any(|path| modules.contains(path));
            if !modules.is_empty()
                && file.path.extension().is_some_and(|extension| extension == "rs")
                && declared(&file.path)
            {
                file.tally.add_role(Roles::TEST);
            }
            if !attributes.is_empty() {
                file.generated = attributes.apply(&file.path, file.generated);
            }
        }
        self.sort();
        self
    }

    /// Orders by path, byte by byte as git does; cheap for runs already in order.
    fn sort(&mut self) {
        self.files.sort_by(|a, b| a.path.as_os_str().cmp(b.path.as_os_str()));
        self.skipped.sort_by(|a, b| a.0.as_os_str().cmp(b.0.as_os_str()));
    }
}

/// One thread's share of the work.
struct Worker<'a> {
    counter: &'a Counter,
    total: &'a Mutex<(TreeReport, Attributes)>,
    report: TreeReport,
    attributes: Vec<PathBuf>,
    buffer: Vec<u8>,
}

impl<'a> Worker<'a> {
    fn new(counter: &'a Counter, total: &'a Mutex<(TreeReport, Attributes)>) -> Self {
        let (report, attributes, buffer) = Default::default();
        Self { counter, total, report, attributes, buffer }
    }

    /// Counts the file at `path`, `below` its root.
    fn count(&mut self, path: &Path, below: &Path) {
        if path.file_name().is_some_and(|name| name == ".gitattributes") {
            self.attributes.push(path.to_owned());
        }
        let counted = if self.counter.languages().may_detect(path) {
            read(path, &mut self.buffer)
                .map_err(Skip::Unreadable)
                .and_then(|()| self.counter.count_below(path, below, &self.buffer))
        } else {
            Err(Skip::Unrecognized)
        };
        match counted {
            Ok(file) => self.report.files.push(file),
            Err(skip) => self.report.skipped.push((path.to_owned(), skip)),
        }
    }
}

impl Drop for Worker<'_> {
    fn drop(&mut self) {
        self.report.sort();
        let Ok(mut total) = self.total.lock() else { return };
        total.0.files.append(&mut self.report.files);
        total.0.skipped.append(&mut self.report.skipped);
        for path in self.attributes.drain(..) {
            if let Ok(text) = std::fs::read_to_string(&path) {
                total.1.add(path.parent().unwrap_or(Path::new("")), &text);
            }
        }
    }
}

fn read(path: &Path, buffer: &mut Vec<u8>) -> io::Result<()> {
    buffer.clear();
    File::open(path)?.read_to_end(buffer).map(drop)
}

fn finish(total: Mutex<(TreeReport, Attributes)>) -> TreeReport {
    let (report, mut attributes) =
        total.into_inner().unwrap_or_else(|poisoned| poisoned.into_inner());
    attributes.sort();
    report.finish(attributes)
}

pub(super) fn walk(walk: &Walk, counter: &Counter) -> Result<TreeReport, ignore::Error> {
    let mut builder = WalkBuilder::new(&walk.roots[0]);
    for root in &walk.roots[1..] {
        builder.add(root);
    }
    builder
        .hidden(!walk.hidden)
        .ignore(walk.ignore_files)
        .git_ignore(walk.git_ignore)
        .git_global(walk.git_ignore)
        .git_exclude(walk.git_ignore)
        .parents(walk.parents)
        .threads(std::thread::available_parallelism().map_or(1, usize::from));
    let mut overrides = OverrideBuilder::new(".");
    for pattern in &walk.exclude {
        overrides.add(&format!("!{pattern}"))?;
    }
    builder.overrides(overrides.build()?);
    let total = Mutex::default();
    builder.build_parallel().run(|| {
        let mut worker = Worker::new(counter, &total);
        Box::new(move |entry| {
            match entry {
                Ok(entry) if entry.file_type().is_some_and(|kind| kind.is_file()) => {
                    let (path, depth) = (entry.path(), entry.depth());
                    let root = path.ancestors().nth(depth).filter(|_| depth > 0);
                    let below = root.and_then(|root| path.strip_prefix(root).ok());
                    worker.count(path, below.unwrap_or(path));
                }
                Ok(_) => {}
                Err(error) => {
                    let (path, error) = unreadable(error);
                    worker.report.skipped.push((path, Skip::Unreadable(error)));
                }
            }
            WalkState::Continue
        })
    });
    Ok(finish(total))
}

fn unreadable(error: ignore::Error) -> (PathBuf, io::Error) {
    match error {
        ignore::Error::WithPath { path, err } => (path, unreadable(*err).1),
        ignore::Error::WithDepth { err, .. } => unreadable(*err),
        error => {
            let kind = error.io_error().map_or(io::ErrorKind::Other, io::Error::kind);
            (PathBuf::new(), error.into_io_error().unwrap_or_else(|| kind.into()))
        }
    }
}

impl Counter {
    /// Counts the files at `paths`, on every core.
    ///
    /// Directories in a relative path say what a file is for, as with [`Counter::count`].
    pub fn count_paths<P: AsRef<Path> + Sync>(&self, paths: &[P]) -> TreeReport {
        let (total, next) = (Mutex::default(), AtomicUsize::new(0));
        let threads = std::thread::available_parallelism().map_or(1, usize::from);
        std::thread::scope(|scope| {
            for _ in 0..threads.min(paths.len()) {
                scope.spawn(|| {
                    let mut worker = Worker::new(self, &total);
                    while let Some(path) = paths.get(next.fetch_add(1, Ordering::Relaxed)) {
                        worker.count(path.as_ref(), path.as_ref());
                    }
                });
            }
        });
        finish(total)
    }
}
