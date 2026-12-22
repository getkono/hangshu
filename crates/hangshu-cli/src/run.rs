use std::{
    ffi::OsString,
    fs,
    io::{self, BufWriter, Read, Write},
    path::{Path, PathBuf},
};

use hangshu::{Counter, Language, Registry, Skip, TreeReport, Walk};

use crate::{
    args::{Args, Format},
    output,
};

pub(crate) enum Error {
    Io(io::Error),
    Usage(String),
}

impl From<io::Error> for Error {
    fn from(error: io::Error) -> Self {
        Self::Io(error)
    }
}

/// Runs the command, and returns whether everything asked for was counted.
pub(crate) fn run(args: &Args) -> Result<bool, Error> {
    let mut out = BufWriter::new(io::stdout().lock());
    if args.languages {
        output::table::languages(&mut out)?;
        out.flush()?;
        return Ok(true);
    }
    let types = types(args)?;
    if args.lines {
        let clean = lines(args, &mut out)?;
        out.flush()?;
        return Ok(clean);
    }
    let mut report = count(args)?;
    if !types.is_empty() {
        report.files.retain(|file| types.contains(&file.language));
    }
    match args.format {
        Format::Table => output::table::write(&mut out, args, &report)?,
        Format::Csv => output::csv::write(&mut out, args, &report)?,
        Format::Json => output::json::document(&mut out, args, &report)?,
        Format::Jsonl => output::json::files(&mut out, args, &report)?,
    }
    out.flush()?;
    output::notices(args, &report)
}

fn types(args: &Args) -> Result<Vec<Language>, Error> {
    let known = |name: &String| {
        Language::named(name.trim())
            .ok_or_else(|| Error::Usage(format!("unknown language: {name}")))
    };
    args.types.iter().map(known).collect()
}

fn count(args: &Args) -> Result<TreeReport, Error> {
    let counter = Counter::new();
    if let Some(list) = &args.files_from {
        let list = if list == Path::new("-") { stdin()? } else { fs::read(list)? };
        return Ok(counter.count_paths(&split(&list, if args.null { 0 } else { b'\n' })));
    }
    let (dashes, paths): (Vec<_>, Vec<_>) =
        args.paths.iter().partition(|path| *path == Path::new("-"));
    let mut report = TreeReport::default();
    if !paths.is_empty() || dashes.is_empty() {
        let mut roots = paths.into_iter();
        let mut walk = Walk::new(roots.next().map_or(Path::new("."), PathBuf::as_path));
        for root in roots {
            walk = walk.and(root);
        }
        for pattern in &args.exclude {
            walk = walk.exclude(pattern);
        }
        let walk = walk
            .hidden(args.hidden)
            .ignore_files(!args.no_ignore && !args.no_ignore_dot)
            .git_ignore(!args.no_ignore && !args.no_ignore_vcs)
            .parents(!args.no_ignore && !args.no_ignore_parent);
        report = walk.count(&counter).map_err(|error| Error::Usage(error.to_string()))?;
    }
    if !dashes.is_empty() {
        let name = args.stdin_name.clone().unwrap_or_else(|| "-".into());
        match counter.count(&name, &stdin()?) {
            Ok(file) => report.files.push(file),
            Err(skip) => report.skipped.push((name, skip)),
        }
    }
    Ok(report)
}

fn lines(args: &Args, out: &mut impl Write) -> Result<bool, Error> {
    if args.paths.is_empty() {
        return Err(Error::Usage("--lines needs a file".into()));
    }
    let mut clean = true;
    for path in &args.paths {
        let (name, bytes) = if path == Path::new("-") {
            (args.stdin_name.as_ref().unwrap_or(path), stdin())
        } else {
            (path, fs::read(path))
        };
        let result = bytes.map_err(Skip::Unreadable).and_then(|bytes| {
            let detection = Registry::builtin().detect(name, &bytes).ok_or(Skip::Unrecognized)?;
            Ok((detection.language, bytes))
        });
        match result {
            Ok((language, bytes)) => {
                let issues = output::lines::write(out, args.format, name, language, &bytes)?;
                clean &= issues.is_empty() || !args.strict;
                for issue in issues {
                    eprintln!("hangshu: {}:{}: {issue}", name.display(), issue.line().unwrap_or(1));
                }
            }
            Err(skip) => {
                clean = false;
                eprintln!("hangshu: {}: {skip}", name.display());
            }
        }
    }
    Ok(clean)
}

fn stdin() -> io::Result<Vec<u8>> {
    let mut bytes = Vec::new();
    io::stdin().lock().read_to_end(&mut bytes)?;
    Ok(bytes)
}

fn split(list: &[u8], separator: u8) -> Vec<PathBuf> {
    let paths = list.split(|&byte| byte == separator).filter(|path| !path.is_empty());
    paths.map(|path| PathBuf::from(os_string(path))).collect()
}

#[cfg(unix)]
fn os_string(bytes: &[u8]) -> OsString {
    std::os::unix::ffi::OsStringExt::from_vec(bytes.to_vec())
}

#[cfg(not(unix))]
fn os_string(bytes: &[u8]) -> OsString {
    String::from_utf8_lossy(bytes.strip_suffix(b"\r").unwrap_or(bytes)).into_owned().into()
}
