use std::{
    io::{self, Write},
    path::Path,
};

use hangshu::{Counter, Issue, Kind, Language, Line};
use serde::Serialize;

use crate::args::Format;

#[derive(Serialize)]
struct Record<'a> {
    path: String,
    line: u32,
    kind: Kind,
    language: Language,
    facts: Vec<&'a str>,
    roles: Vec<&'a str>,
}

/// Prints one row per line of `bytes`, and returns the issues found.
pub(crate) fn write(
    out: &mut impl Write,
    format: Format,
    path: &Path,
    language: Language,
    bytes: &[u8],
) -> io::Result<Vec<Issue>> {
    let mut lines: Vec<Line> = Vec::new();
    let issues = Counter::new().scan(language, bytes, |line| lines.push(line));
    let record = |line: &Line| Record {
        path: path.display().to_string(),
        line: line.number,
        kind: line.kind,
        language: line.language,
        facts: line.facts.names().collect(),
        roles: line.roles.names().collect(),
    };
    match format {
        Format::Table => {
            let digits = lines.len().to_string().len();
            let names = lines.iter().map(|line| line.language.name().chars().count());
            let width = names.max().unwrap_or(0);
            for (line, text) in lines.iter().zip(bytes.split(|&byte| byte == b'\n')) {
                let (number, language) = (line.number, line.language);
                let text = String::from_utf8_lossy(text);
                let row =
                    format!("{number:digits$}  {:7}  {language:width$}  {text}", kind(line.kind));
                writeln!(out, "{}", row.trim_end())?;
            }
        }
        Format::Json => {
            serde_json::to_writer(&mut *out, &lines.iter().map(record).collect::<Vec<_>>())?;
            writeln!(out)?;
        }
        Format::Jsonl => {
            for line in &lines {
                serde_json::to_writer(&mut *out, &record(line))?;
                writeln!(out)?;
            }
        }
        Format::Csv => {
            writeln!(out, "line,kind,language")?;
            for line in &lines {
                writeln!(out, "{},{},{}", line.number, kind(line.kind), line.language)?;
            }
        }
    }
    Ok(issues)
}

const fn kind(kind: Kind) -> &'static str {
    match kind {
        Kind::Code => "code",
        Kind::Comment => "comment",
        Kind::Blank => "blank",
    }
}
