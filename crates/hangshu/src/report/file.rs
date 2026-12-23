use std::path::PathBuf;

use super::{Issue, Tally};
use crate::{Counts, Encoding, Generated, Language, Roles, Rule};

/// One counted file.
#[derive(Clone, Debug)]
pub struct FileReport {
    /// The path it was counted under; empty when it was counted without one.
    pub path: PathBuf,
    /// The language of the file itself.
    pub language: Language,
    /// How its text is stored.
    pub encoding: Encoding,
    /// Why it was taken for generated, if it was.
    pub generated: Option<Generated>,
    /// Everything that could not be read with certainty.
    pub issues: Vec<Issue>,
    /// Files, or directories of files, that this one declares to be test code, as Rust's
    /// `#[cfg(test)] mod tests;` does. Counting several files together applies this already.
    pub test_modules: Vec<PathBuf>,
    pub(crate) tally: Tally,
    pub(crate) rule: Rule,
}

impl FileReport {
    /// The whole file, embedded languages included.
    pub fn counts(&self) -> Counts {
        self.tally.counts(self.rule)
    }

    /// The same totals, split by the language each line is written in.
    pub fn languages(&self) -> impl Iterator<Item = (Language, Counts)> {
        self.tally
            .languages()
            .into_iter()
            .map(|language| (language, self.tally.counts_of(self.rule, |of, _| of == language)))
    }

    /// The same totals, split into lines of the same language and exactly the same roles.
    pub fn parts(&self) -> impl Iterator<Item = (Language, Roles, Counts)> {
        self.tally.parts().into_iter().map(|(language, roles)| {
            let counts = self.tally.counts_of(self.rule, |of, has| (of, has) == (language, roles));
            (language, roles, counts)
        })
    }

    /// The lines that have every one of `roles`.
    pub fn role(&self, roles: Roles) -> Counts {
        self.tally.counts_of(self.rule, |_, has| has.has(roles))
    }

    /// The lines behind every total here, to add to those of other files.
    pub fn tally(&self) -> &Tally {
        &self.tally
    }

    /// The same report under another rule, without reading the file again.
    #[must_use]
    pub fn with_rule(mut self, rule: Rule) -> Self {
        self.rule = rule;
        self
    }
}

/// Why a file was not counted.
#[derive(Debug)]
#[non_exhaustive]
pub enum Skip {
    /// It holds binary data.
    Binary,
    /// No known language claims it.
    Unrecognized,
    /// It is no regular file, but a symbolic link, a pipe or a device. What a link leads to is counted
    /// where it lies.
    Irregular,
    /// It could not be read.
    Unreadable(std::io::Error),
}

impl std::fmt::Display for Skip {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Binary => f.write_str("binary"),
            Self::Unrecognized => f.write_str("unrecognized language"),
            Self::Irregular => f.write_str("not a regular file"),
            Self::Unreadable(error) => write!(f, "unreadable: {error}"),
        }
    }
}

impl std::error::Error for Skip {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Unreadable(error) => Some(error),
            Self::Binary | Self::Unrecognized | Self::Irregular => None,
        }
    }
}
