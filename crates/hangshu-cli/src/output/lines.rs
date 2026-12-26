use std::{
    io::{self, Write},
    path::Path,
};

use hangshu::{Counter, FileReport, Kind, Language, Line, Skip};
use serde::Serialize;

use super::{CODE, COMMENT, DIM, Paint};
use crate::args::Format;

#[derive(Serialize)]
struct Record<'a> {
    path: &'a str,
    line: u32,
    kind: Kind,
    language: Language,
    facts: Vec<&'a str>,
    roles: Vec<&'a str>,
}

/// Prints one row per line of `bytes`.
pub(crate) fn write(
    out: &mut impl Write,
    format: Format,
    paint: Paint,
    path: &Path,
    bytes: &[u8],
) -> io::Result<Result<FileReport, Skip>> {
    let mut lines: Vec<(Line, String)> = Vec::new();
    let counted = Counter::new().inspect(path, bytes, |line, text| {
        lines.push((line, String::from_utf8_lossy(text).into_owned()));
    });
    let name = path.display().to_string();
    let record = |(line, _): &(Line, String)| Record {
        path: &name,
        line: line.number,
        kind: line.kind,
        language: line.language,
        facts: line.facts.names().collect(),
        roles: line.roles.names().collect(),
    };
    match format {
        Format::Table => {
            let digits = lines.len().to_string().len();
            let names = lines.iter().map(|(line, _)| line.language.name().chars().count());
            let width = names.max().unwrap_or(0);
            for (line, text) in &lines {
                let (number, language) = (line.number, line.language);
                let kind = paint.text(style(line.kind), &format!("{:7}", kind(line.kind)));
                let row = format!("{number:digits$}  {kind}  {language:width$}  {text}");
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
            for (line, _) in &lines {
                writeln!(out, "{},{},{}", line.number, kind(line.kind), line.language)?;
            }
        }
    }
    Ok(counted)
}

const fn style(kind: Kind) -> &'static str {
    match kind {
        Kind::Code => CODE,
        Kind::Comment => COMMENT,
        Kind::Blank => DIM,
    }
}

const fn kind(kind: Kind) -> &'static str {
    match kind {
        Kind::Code => "code",
        Kind::Comment => "comment",
        Kind::Blank => "blank",
    }
}
