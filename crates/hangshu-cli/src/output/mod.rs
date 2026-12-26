//! Reports as text: data on standard output, notices on standard error.

pub(crate) mod csv;
pub(crate) mod json;
pub(crate) mod lines;
pub(crate) mod table;

use std::{
    collections::BTreeMap,
    env,
    io::{self, IsTerminal},
};

use hangshu::{Counts, FileReport, Language, Roles, Skip, TreeReport};

use crate::{
    args::{Args, Color, Sort},
    run::Error,
};

pub(crate) const BOLD: &str = "1";
pub(crate) const DIM: &str = "2";
pub(crate) const NAME: &str = "36";
pub(crate) const CODE: &str = "32";
pub(crate) const COMMENT: &str = "34";

#[derive(Clone, Copy)]
pub(crate) struct Paint(bool);

impl Paint {
    pub(crate) fn new(color: Color) -> Self {
        let set = |name| env::var_os(name).is_some_and(|value| !value.is_empty());
        let dumb = || env::var_os("TERM").is_some_and(|term| term == "dumb");
        Self(match color {
            Color::Auto => io::stdout().is_terminal() && !set("NO_COLOR") && !dumb(),
            Color::Always => true,
            Color::Never => false,
        })
    }

    /// `text` in `style`. Pad it first: the escapes would count towards its width.
    pub(crate) fn text(self, style: &str, text: &str) -> String {
        if self.0 && !style.is_empty() {
            format!("\x1b[{style}m{text}\x1b[0m")
        } else {
            text.to_owned()
        }
    }
}

/// One row of a report.
#[derive(Clone, Debug, Default)]
pub(crate) struct Row {
    pub(crate) name: String,
    /// Of a file.
    pub(crate) language: Option<Language>,
    pub(crate) files: u64,
    pub(crate) counts: Counts,
    pub(crate) tests: Counts,
}

impl Row {
    fn of(file: &FileReport) -> Self {
        Self {
            name: file.path.display().to_string(),
            language: Some(file.language),
            files: 1,
            counts: file.counts(),
            tests: file.role(Roles::TEST),
        }
    }

    fn add(&mut self, other: &Self) {
        self.files += other.files;
        self.counts += other.counts;
        self.tests += other.tests;
    }
}

fn sort(args: &Args, rows: &mut [Row]) {
    rows.sort_by(|a, b| {
        let key = |row: &Row| match args.sort {
            Sort::Name => 0,
            Sort::Files => row.files,
            Sort::Lines => row.counts.lines(),
            Sort::Code => row.counts.code,
            Sort::Comments => row.counts.comments,
            Sort::Blanks => row.counts.blanks,
        };
        key(b).cmp(&key(a)).then_with(|| a.name.cmp(&b.name))
    });
    if args.reverse {
        rows.reverse();
    }
}

/// One row per language. A file counts towards its own language only.
pub(crate) fn languages(args: &Args, report: &TreeReport) -> Vec<Row> {
    let mut rows: BTreeMap<&str, Row> = BTreeMap::new();
    for file in &report.files {
        let own = file.language.name();
        rows.entry(own).or_default().files += 1;
        for (language, roles, counts) in file.parts() {
            let row = rows.entry(if args.compact { own } else { language.name() }).or_default();
            row.counts += counts;
            if roles.has(Roles::TEST) {
                row.tests += counts;
            }
        }
    }
    let named = rows.into_iter().map(|(name, row)| Row { name: name.to_owned(), ..row });
    let mut rows: Vec<_> = named.collect();
    sort(args, &mut rows);
    rows
}

pub(crate) fn files(args: &Args, report: &TreeReport) -> Vec<Row> {
    let mut rows: Vec<_> = report.files.iter().map(Row::of).collect();
    sort(args, &mut rows);
    rows
}

pub(crate) fn total(report: &TreeReport) -> Row {
    let mut total = Row { name: "Total".to_owned(), ..Row::default() };
    report.files.iter().for_each(|file| total.add(&Row::of(file)));
    total
}

/// Says what was not counted, or not with certainty. Returns whether the command succeeded.
pub(crate) fn notices(args: &Args, report: &TreeReport) -> Result<bool, Error> {
    let mut unreadable = 0;
    for (path, skip) in &report.skipped {
        let failed = matches!(skip, Skip::Unreadable(_));
        unreadable += u32::from(failed);
        if failed || args.issues {
            eprintln!("hangshu: {}: {skip}", path.display());
        }
    }
    let mut problems = 0;
    for file in report.files.iter().filter(|file| !file.issues.is_empty()) {
        problems += 1;
        if args.issues {
            issues(file);
        }
    }
    if problems > 0 && !args.issues {
        let files = if problems == 1 { "file" } else { "files" };
        eprintln!("hangshu: {problems} {files} counted with problems; --issues lists them");
    }
    Ok(unreadable == 0 && !(args.strict && problems > 0))
}

pub(crate) fn issues(file: &FileReport) {
    for issue in &file.issues {
        let line = issue.line().map_or(String::new(), |line| format!(":{line}"));
        eprintln!("hangshu: {}{line}: {issue}", file.path.display());
    }
}
