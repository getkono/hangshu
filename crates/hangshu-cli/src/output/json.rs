use std::io::{self, Write};

use hangshu::{Counts, Encoding, FileReport, Generated, Issue, Language, Roles, TreeReport};
use serde::Serialize;

use super::Row;
use crate::args::Args;

#[derive(Serialize)]
struct Document<'a> {
    total: Entry<'a>,
    languages: Vec<Entry<'a>>,
    files: Vec<File<'a>>,
    skipped: Vec<Skipped>,
}

#[derive(Serialize)]
struct Entry<'a> {
    #[serde(skip_serializing_if = "Option::is_none")]
    name: Option<&'a str>,
    files: u64,
    #[serde(flatten)]
    counts: Numbers,
    tests: Numbers,
}

#[derive(Serialize)]
struct Numbers {
    lines: u64,
    #[serde(flatten)]
    counts: Counts,
}

#[derive(Serialize)]
struct File<'a> {
    path: String,
    language: Language,
    #[serde(flatten)]
    counts: Numbers,
    tests: Numbers,
    embedded: Vec<Embedded>,
    encoding: Encoding,
    generated: Option<Generated>,
    issues: &'a [Issue],
}

#[derive(Serialize)]
struct Embedded {
    language: Language,
    #[serde(flatten)]
    counts: Numbers,
}

#[derive(Serialize)]
struct Skipped {
    path: String,
    reason: String,
}

fn numbers(counts: Counts) -> Numbers {
    Numbers { lines: counts.lines(), counts }
}

fn entry<'a>(row: &Row, name: Option<&'a str>) -> Entry<'a> {
    Entry { name, files: row.files, counts: numbers(row.counts), tests: numbers(row.tests) }
}

fn file<'a>(args: &Args, file: &'a FileReport) -> File<'a> {
    let embedded = file.languages().filter(|(of, _)| !args.compact && *of != file.language);
    File {
        path: file.path.display().to_string(),
        language: file.language,
        counts: numbers(file.counts()),
        tests: numbers(file.role(Roles::TEST)),
        embedded: embedded
            .map(|(language, counts)| Embedded { language, counts: numbers(counts) })
            .collect(),
        encoding: file.encoding,
        generated: file.generated,
        issues: &file.issues,
    }
}

pub(crate) fn document(out: &mut impl Write, args: &Args, report: &TreeReport) -> io::Result<()> {
    let rows = super::languages(args, report);
    let skipped = |(path, skip): &(std::path::PathBuf, hangshu::Skip)| Skipped {
        path: path.display().to_string(),
        reason: skip.to_string(),
    };
    let document = Document {
        total: entry(&super::total(report), None),
        languages: rows.iter().map(|row| entry(row, Some(&row.name))).collect(),
        files: report.files.iter().map(|report| file(args, report)).collect(),
        skipped: report.skipped.iter().map(skipped).collect(),
    };
    serde_json::to_writer(&mut *out, &document)?;
    writeln!(out)
}

pub(crate) fn files(out: &mut impl Write, args: &Args, report: &TreeReport) -> io::Result<()> {
    for report in &report.files {
        serde_json::to_writer(&mut *out, &file(args, report))?;
        writeln!(out)?;
    }
    Ok(())
}
