use std::path::PathBuf;

use clap::{Parser, ValueEnum};

/// Count lines of code, comments and blanks.
///
/// Exits with 1 if a file could not be read, and with 2 if the command line is wrong.
#[derive(Debug, Parser)]
#[command(name = "hangshu", version = VERSION)]
pub(crate) struct Args {
    /// Files and directories to count; `-` reads one file from standard input [default: .]
    #[arg(value_name = "PATH")]
    pub(crate) paths: Vec<PathBuf>,

    /// Leave out files matching this pattern, written as in a .gitignore
    #[arg(short, long, value_name = "GLOB")]
    pub(crate) exclude: Vec<String>,

    /// Count only files in these languages
    #[arg(short, long, value_name = "LANGUAGE", value_delimiter = ',')]
    pub(crate) types: Vec<String>,

    /// Count hidden files too
    #[arg(long)]
    pub(crate) hidden: bool,

    /// Count ignored files too
    #[arg(long)]
    pub(crate) no_ignore: bool,

    /// Do not obey .ignore files
    #[arg(long)]
    pub(crate) no_ignore_dot: bool,

    /// Do not obey ignore files in parent directories
    #[arg(long)]
    pub(crate) no_ignore_parent: bool,

    /// Do not obey .gitignore files
    #[arg(long)]
    pub(crate) no_ignore_vcs: bool,

    /// Count exactly the files listed in FILE, one per line; `-` reads the list from standard input
    #[arg(long, value_name = "FILE", conflicts_with_all = ["paths", "exclude"])]
    pub(crate) files_from: Option<PathBuf>,

    /// The list in --files-from is separated by NUL, not newlines
    #[arg(short = '0', long, requires = "files_from")]
    pub(crate) null: bool,

    /// The file name that says what language `-` is in
    #[arg(long, value_name = "NAME")]
    pub(crate) stdin_name: Option<PathBuf>,

    /// Show every file
    #[arg(short, long)]
    pub(crate) files: bool,

    /// Count embedded languages as the file they are in
    #[arg(short = 'C', long)]
    pub(crate) compact: bool,

    /// Show how much of each row is test code
    #[arg(long)]
    pub(crate) tests: bool,

    /// Order by this column, largest first
    #[arg(short, long, value_enum, default_value_t = Sort::Code)]
    pub(crate) sort: Sort,

    /// Reverse the order
    #[arg(short, long)]
    pub(crate) reverse: bool,

    /// Print in this format
    #[arg(long, value_enum, default_value_t = Format::Table)]
    pub(crate) format: Format,

    /// Colour what is printed for reading
    #[arg(long, value_name = "WHEN", value_enum, default_value_t = Color::Auto)]
    pub(crate) color: Color,

    /// Print every line with its kind and language, instead of totals
    #[arg(long, conflicts_with_all = ["files", "compact", "tests", "languages"])]
    pub(crate) lines: bool,

    /// List every problem found and every file skipped, on standard error
    #[arg(long)]
    pub(crate) issues: bool,

    /// Exit with 1 if any file has problems, such as an unterminated string
    #[arg(long)]
    pub(crate) strict: bool,

    /// List the known languages and their files, and exit
    #[arg(short, long)]
    pub(crate) languages: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, ValueEnum)]
pub(crate) enum Sort {
    Name,
    Files,
    Lines,
    Code,
    Comments,
    Blanks,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, ValueEnum)]
pub(crate) enum Format {
    /// For reading
    Table,
    /// One document
    Json,
    /// One object per file, or per line with --lines
    Jsonl,
    /// One row per language, or per file with --files
    Csv,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, ValueEnum)]
pub(crate) enum Color {
    /// On a terminal, unless NO_COLOR is set
    Auto,
    Always,
    Never,
}

const VERSION: &str = concat!(
    env!("CARGO_PKG_VERSION"),
    "\ncommit:   ",
    env!("HANGSHU_COMMIT"),
    "\nbuilt:    ",
    env!("HANGSHU_BUILT"),
    "\nprofile:  ",
    env!("HANGSHU_PROFILE"),
    "\nrustc:    ",
    env!("HANGSHU_RUSTC"),
    "\ntarget:   ",
    env!("HANGSHU_TARGET"),
);
