use std::{
    env,
    io::{self, IsTerminal, Write},
};

use hangshu::{Registry, TreeReport};

use super::Row;
use crate::args::Args;

const HEADER: [&str; 6] = ["Files", "Lines", "Code", "Comments", "Blanks", "Tests"];

pub(crate) fn write(out: &mut impl Write, args: &Args, report: &TreeReport) -> io::Result<()> {
    let rows = if args.files { super::files(args, report) } else { super::languages(args, report) };
    let title = if args.files { "File" } else { "Language" };
    let total = super::total(report);
    let columns = if args.tests { 6 } else { 5 };
    let cells = |row: &Row| {
        let counts = row.counts;
        [row.files, counts.lines(), counts.code, counts.comments, counts.blanks, row.tests.lines()]
            .map(|number| number.to_string())
    };
    let names = rows.iter().map(|row| row.name.chars().count());
    let name = names.chain([title.len(), total.name.len()]).max().unwrap_or(0);
    // Every column's largest number is its total.
    let widest = cells(&total);
    let widths: Vec<_> = widest.iter().zip(HEADER).map(|(n, h)| n.len().max(h.len())).collect();
    let width = name + widths[..columns].iter().map(|width| width + 2).sum::<usize>();
    let bold = io::stdout().is_terminal() && env::var_os("NO_COLOR").is_none_or(|v| v.is_empty());
    let (on, off) = if bold { ("\x1b[1m", "\x1b[0m") } else { ("", "") };
    let line = |out: &mut dyn Write, first: &str, cells: &[String; 6]| {
        write!(out, "{first:name$}")?;
        for (cell, width) in cells.iter().zip(&widths).take(columns) {
            write!(out, "  {cell:>width$}")?;
        }
        Ok::<_, io::Error>(())
    };
    write!(out, "{on}")?;
    line(out, title, &HEADER.map(String::from))?;
    writeln!(out, "{off}\n{}", "─".repeat(width))?;
    for row in &rows {
        line(out, &row.name, &cells(row))?;
        writeln!(out)?;
    }
    writeln!(out, "{}", "─".repeat(width))?;
    write!(out, "{on}")?;
    line(out, &total.name, &widest)?;
    writeln!(out, "{off}")
}

pub(crate) fn languages(out: &mut impl Write) -> io::Result<()> {
    let mut languages: Vec<_> = Registry::builtin().languages().collect();
    languages.sort_by_key(|language| language.name().to_lowercase());
    let width = languages.iter().map(|language| language.name().chars().count()).max().unwrap_or(0);
    for language in languages {
        let extensions = language.extensions().iter().map(|extension| format!(".{extension}"));
        let names = language.filenames().iter().map(|name| (*name).to_owned());
        let files = extensions.chain(names).collect::<Vec<_>>().join(" ");
        writeln!(out, "{}", format!("{language:width$}  {files}").trim_end())?;
    }
    Ok(())
}
