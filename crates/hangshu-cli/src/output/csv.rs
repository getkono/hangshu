use std::{
    borrow::Cow,
    io::{self, Write},
};

use hangshu::TreeReport;

use crate::args::Args;

pub(crate) fn write(out: &mut impl Write, args: &Args, report: &TreeReport) -> io::Result<()> {
    let rows = if args.files { super::files(args, report) } else { super::languages(args, report) };
    let title = if args.files { "file,language" } else { "language" };
    let tests = if args.tests { ",tests" } else { "" };
    writeln!(out, "{title},files,lines,code,comments,blanks{tests}")?;
    for row in rows {
        let (name, counts) = (quote(&row.name), row.counts);
        let (lines, code) = (counts.lines(), counts.code);
        write!(out, "{name},")?;
        if let Some(language) = row.language {
            write!(out, "{},", quote(language.name()))?;
        }
        write!(out, "{},{lines},{code},{},{}", row.files, counts.comments, counts.blanks)?;
        if args.tests {
            write!(out, ",{}", row.tests.lines())?;
        }
        writeln!(out)?;
    }
    Ok(())
}

fn quote(text: &str) -> Cow<'_, str> {
    if text.contains([',', '"', '\n', '\r']) {
        format!("\"{}\"", text.replace('"', "\"\"")).into()
    } else {
        text.into()
    }
}
