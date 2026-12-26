use std::{
    collections::HashSet,
    fs::File,
    io::{self, Read},
    path::{Path, PathBuf},
    sync::{
        Mutex, PoisonError,
        atomic::{AtomicUsize, Ordering},
    },
};

use ignore::{WalkBuilder, WalkState, overrides::OverrideBuilder};

use super::{InvalidPattern, Walk};
use crate::{
    Counter, Counts, FileReport, Roles, Skip,
    role::{GitAttributes, read_git_attributes},
};

/// Many files, counted together.
#[derive(Debug, Default)]
#[non_exhaustive]
pub struct TreeReport {
    /// Every counted file, by path.
    pub files: Vec<FileReport>,
    /// Every file or directory that was not counted, by path, and why.
    pub skipped: Vec<(PathBuf, Skip)>,
    /// Whether it stopped early, so that files are missing here without a word on which.
    pub cancelled: bool,
}

impl TreeReport {
    /// All files together.
    pub fn counts(&self) -> Counts {
        self.files.iter().map(FileReport::counts).sum()
    }

    /// Marks what only other files say: test modules, and `.gitattributes`.
    fn mark(&mut self, attributes: &GitAttributes) {
        let modules: HashSet<_> =
            self.files.iter_mut().flat_map(|file| std::mem::take(&mut file.test_modules)).collect();
        for file in &mut self.files {
            let declared = |path: &Path| path.ancestors().any(|path| modules.contains(path));
            if !modules.is_empty()
                && file.path.extension().is_some_and(|extension| extension == "rs")
                && declared(&file.path)
            {
                file.tally.set_role(Roles::TEST, true);
            }
            if !attributes.is_empty() {
                file.generated = attributes.apply(&file.path, file.generated);
                file.tally.set_role(Roles::GENERATED, file.generated.is_some());
            }
        }
    }

    /// Orders by path, byte by byte as git does; cheap for runs already in order.
    fn sort(&mut self) {
        self.files.sort_by(|a, b| a.path.as_os_str().cmp(b.path.as_os_str()));
        self.skipped.sort_by(|a, b| a.0.as_os_str().cmp(b.0.as_os_str()));
    }
}

/// What the threads have in common.
struct Shared<'a> {
    counter: &'a Counter,
    /// What the files are relative to.
    base: &'a Path,
    total: Mutex<TreeReport>,
    /// The directories searched for a `.gitattributes`, and those found.
    searched: Mutex<HashSet<PathBuf>>,
    attributes: Mutex<Vec<(PathBuf, String)>>,
}

/// One thread's share of the work.
struct Worker<'a> {
    shared: &'a Shared<'a>,
    report: TreeReport,
    directory: PathBuf,
    buffer: Vec<u8>,
}

impl<'a> Worker<'a> {
    fn new(shared: &'a Shared<'a>) -> Self {
        // No path is in a directory called "\0", so the first file starts a search.
        let directory = PathBuf::from("\0");
        Self { shared, report: TreeReport::default(), directory, buffer: Vec::new() }
    }

    /// Looks for `.gitattributes` in `directory` and those above it.
    fn search(&mut self, directory: &Path) {
        self.directory = directory.to_owned();
        for directory in directory.ancestors() {
            let Ok(mut searched) = self.shared.searched.lock() else { return };
            if !searched.insert(directory.to_owned()) {
                return;
            }
            drop(searched);
            if let Some(text) = read_git_attributes(&self.shared.base.join(directory))
                && let Ok(mut attributes) = self.shared.attributes.lock()
            {
                attributes.push((directory.to_owned(), text));
            }
        }
    }

    /// Counts the file at `source`, reported as `path`, which is `below` its root.
    fn count(&mut self, source: &Path, path: &Path, below: &Path) {
        let counter = self.shared.counter;
        if counter.finds_roles()
            && let Some(directory) = path.parent().filter(|directory| *directory != self.directory)
        {
            self.search(directory);
        }
        let counted = if counter.languages().may_detect(path) {
            read(source, &mut self.buffer)
                .map_err(Skip::Unreadable)
                .and_then(|size| counter.count_below(path, below, &self.buffer[..size]))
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
        let Ok(mut total) = self.shared.total.lock() else { return };
        total.files.append(&mut self.report.files);
        total.skipped.append(&mut self.report.skipped);
    }
}

/// Reads the file at `path` over the start of `buffer`, which only ever grows, and returns its size.
///
/// `Read::read_to_end` makes twice the system calls, which on a warm cache are most of the work.
fn read(path: &Path, buffer: &mut Vec<u8>) -> io::Result<usize> {
    let mut file = File::open(path)?;
    let size = usize::try_from(file.metadata()?.len()).unwrap_or(0);
    let mut filled = 0;
    loop {
        if filled == buffer.len() {
            let needed = (filled.max(size) + 1).next_multiple_of(64 * 1024);
            buffer.resize(needed.max(2 * filled), 0);
        }
        match file.read(&mut buffer[filled..]) {
            // Some files, as those in `/proc`, claim to be empty.
            Ok(0) => return Ok(filled),
            Ok(read) if filled + read == size => return Ok(size),
            Ok(read) => filled += read,
            Err(error) if error.kind() == io::ErrorKind::Interrupted => {}
            Err(error) => return Err(error),
        }
    }
}

impl<'a> Shared<'a> {
    fn new(counter: &'a Counter, base: &'a Path) -> Self {
        let (total, searched, attributes) = Default::default();
        Self { counter, base, total, searched, attributes }
    }

    fn finish<'r>(self, roots: impl IntoIterator<Item = &'r Path>) -> TreeReport {
        let mut report = self.total.into_inner().unwrap_or_else(PoisonError::into_inner);
        report.sort();
        report.cancelled = self.counter.is_cancelled();
        if self.counter.finds_roles() {
            let texts = self.attributes.into_inner().unwrap_or_else(PoisonError::into_inner);
            report.mark(&GitAttributes::new(self.base, roots, texts));
        }
        report
    }
}

pub(super) fn walk(walk: &Walk, counter: &Counter) -> Result<TreeReport, InvalidPattern> {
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
        let added = overrides.add(&format!("!{pattern}"));
        added.map_err(|_| InvalidPattern(pattern.clone()))?;
    }
    let overrides = overrides.build();
    builder.overrides(overrides.map_err(|_| InvalidPattern(walk.exclude.join(" ")))?);
    let shared = Shared::new(counter, Path::new(""));
    builder.build_parallel().run(|| {
        let mut worker = Worker::new(&shared);
        Box::new(move |entry| {
            if counter.is_cancelled() {
                return WalkState::Quit;
            }
            match entry {
                Ok(entry) if entry.file_type().is_some_and(|kind| kind.is_file()) => {
                    let (path, depth) = (entry.path(), entry.depth());
                    let root = path.ancestors().nth(depth).filter(|_| depth > 0);
                    let below = root.and_then(|root| path.strip_prefix(root).ok());
                    worker.count(path, path, below.unwrap_or(path));
                }
                Ok(entry) if entry.file_type().is_some_and(|kind| kind.is_dir()) => {}
                Ok(entry) => worker.report.skipped.push((entry.into_path(), Skip::Irregular)),
                Err(error) => {
                    let (path, error) = unreadable(error);
                    worker.report.skipped.push((path, Skip::Unreadable(error)));
                }
            }
            WalkState::Continue
        })
    });
    Ok(shared.finish(walk.roots.iter().map(PathBuf::as_path)))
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
    /// Counts `files`, each a path from `root`, on every core.
    ///
    /// They are reported by the paths given, and only the directories in those say what a file is
    /// for. `root` may be empty. Only regular files are read, so none can block or count twice.
    pub fn count_files<P: AsRef<Path> + Sync>(
        &self,
        root: impl AsRef<Path>,
        files: &[P],
    ) -> TreeReport {
        let root = root.as_ref();
        let (shared, next) = (Shared::new(self, root), AtomicUsize::new(0));
        let threads = std::thread::available_parallelism().map_or(1, usize::from);
        std::thread::scope(|scope| {
            for _ in 0..threads.min(files.len()) {
                scope.spawn(|| {
                    let mut worker = Worker::new(&shared);
                    while let Some(file) = files.get(next.fetch_add(1, Ordering::Relaxed)) {
                        if self.is_cancelled() {
                            break;
                        }
                        let file = file.as_ref();
                        let source = root.join(file);
                        match std::fs::symlink_metadata(&source) {
                            Ok(found) if !found.is_file() => {
                                worker.report.skipped.push((file.to_owned(), Skip::Irregular));
                            }
                            _ => worker.count(&source, file, file),
                        }
                    }
                });
            }
        });
        shared.finish([Path::new("")])
    }
}
