//! Reads `path<TAB>language` lines, `?` for whatever is detected, and prints how each was counted.

use std::{
    fs,
    io::{self, BufRead, BufWriter, Write},
};

use hangshu::{Counter, Kind, Language, Registry, Rule};

fn main() -> io::Result<()> {
    let mut out = BufWriter::new(io::stdout().lock());
    if std::env::args().nth(1).as_deref() == Some("languages") {
        for language in Registry::builtin().languages() {
            writeln!(out, "{}", language.name())?;
        }
        return Ok(());
    }
    let counter = Counter::new();
    let mark = |kind| match kind {
        Kind::Code => 'c',
        Kind::Comment => '#',
        Kind::Blank => '.',
    };
    for row in io::stdin().lock().lines() {
        let row = row?;
        let (path, asked) = row.split_once('\t').expect("path<TAB>language");
        let bytes = fs::read(path)?;
        let report = counter.count(path.as_ref(), &bytes).ok();
        let detected = report.as_ref().map(|report| report.language);
        let generated = report.is_some_and(|report| report.generated.is_some());
        let language = if asked == "?" { detected } else { Language::named(asked) };
        let (mut kinds, mut region) = (String::new(), String::new());
        if let Some(language) = language {
            counter.scan(language, bytes.strip_prefix(b"\xef\xbb\xbf").unwrap_or(&bytes), |line| {
                kinds.push(mark(line.kind));
                region.push(mark(Rule::REGION.kind(line.facts)));
            });
        }
        let name = |language: Option<Language>| language.map_or("", Language::name);
        let (detected, language) = (name(detected), name(language));
        writeln!(out, "{path}\t{detected}\t{language}\t{kinds}\t{region}\t{generated}")?;
    }
    Ok(())
}
