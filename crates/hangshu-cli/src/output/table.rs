use std::io::{self, Write};

use hangshu::{Registry, TreeReport};

use super::{BOLD, CODE, COMMENT, DIM, NAME, Paint, Row};
use crate::args::Args;

const HEADER: [&str; 6] = ["Files", "Lines", "Code", "Comments", "Blanks", "Tests"];
const STYLES: [&str; 6] = ["", "", CODE, COMMENT, DIM, ""];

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
    let paint = Paint::new(args.color);
    let line = |first: &str, cells: &[String; 6], name_style: &str, styles: [&str; 6]| {
        let mut line = paint.text(name_style, &format!("{first:name$}"));
        for ((cell, width), style) in cells.iter().zip(&widths).zip(styles).take(columns) {
            line += &paint.text(style, &format!("  {cell:>width$}"));
        }
        line
    };
    let bold =
        |first: &str, cells: &[String; 6]| paint.text(BOLD, &line(first, cells, "", [""; 6]));
    let rule = paint.text(DIM, &"─".repeat(width));
    writeln!(out, "{}\n{rule}", bold(title, &HEADER.map(String::from)))?;
    for row in &rows {
        writeln!(out, "{}", line(&row.name, &cells(row), NAME, STYLES))?;
    }
    writeln!(out, "{rule}\n{}", bold(&total.name, &widest))
}

pub(crate) fn languages(out: &mut impl Write, paint: Paint) -> io::Result<()> {
    let mut languages: Vec<_> = Registry::builtin().languages().collect();
    languages.sort_by_key(|language| language.name().to_lowercase());
    let width = languages.iter().map(|language| language.name().chars().count()).max().unwrap_or(0);
    for language in languages {
        let extensions = language.extensions().iter().map(|extension| format!(".{extension}"));
        let names = language.filenames().iter().map(|name| (*name).to_owned());
        let files = extensions.chain(names).collect::<Vec<_>>().join(" ");
        let name = format!("{language:width$}");
        let name = if files.is_empty() { name.trim_end() } else { &name };
        writeln!(out, "{}", format!("{}  {files}", paint.text(NAME, name)).trim_end())?;
    }
    Ok(())
}
