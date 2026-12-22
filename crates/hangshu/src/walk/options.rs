use std::path::{Path, PathBuf};

use super::TreeReport;
use crate::Counter;

/// Finds the files under some paths, leaving out hidden and ignored ones.
#[derive(Clone, Debug)]
pub struct Walk {
    pub(super) roots: Vec<PathBuf>,
    pub(super) hidden: bool,
    pub(super) ignore_files: bool,
    pub(super) git_ignore: bool,
    pub(super) parents: bool,
    pub(super) exclude: Vec<String>,
}

impl Walk {
    /// Walks `root`.
    pub fn new(root: impl AsRef<Path>) -> Self {
        Self {
            roots: vec![root.as_ref().to_owned()],
            hidden: false,
            ignore_files: true,
            git_ignore: true,
            parents: true,
            exclude: Vec::new(),
        }
    }

    /// Also walks `root`.
    #[must_use]
    pub fn and(mut self, root: impl AsRef<Path>) -> Self {
        self.roots.push(root.as_ref().to_owned());
        self
    }

    /// Whether to count hidden files. Off by default.
    #[must_use]
    pub fn hidden(mut self, on: bool) -> Self {
        self.hidden = on;
        self
    }

    /// Whether to obey `.ignore` files. On by default.
    #[must_use]
    pub fn ignore_files(mut self, on: bool) -> Self {
        self.ignore_files = on;
        self
    }

    /// Whether to obey git's ignore files. On by default.
    #[must_use]
    pub fn git_ignore(mut self, on: bool) -> Self {
        self.git_ignore = on;
        self
    }

    /// Whether to obey ignore files in the directories above. On by default.
    #[must_use]
    pub fn parents(mut self, on: bool) -> Self {
        self.parents = on;
        self
    }

    /// Leaves out what matches `pattern`, written as in a `.gitignore`.
    #[must_use]
    pub fn exclude(mut self, pattern: impl Into<String>) -> Self {
        self.exclude.push(pattern.into());
        self
    }

    /// Counts every file found.
    ///
    /// # Errors
    ///
    /// When a [`Walk::exclude`] pattern is malformed. A file or directory that cannot be read is
    /// not an error, but listed in [`TreeReport::skipped`].
    pub fn count(&self, counter: &Counter) -> Result<TreeReport, InvalidPattern> {
        super::parallel::walk(self, counter)
    }
}

/// A [`Walk::exclude`] pattern that is malformed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InvalidPattern(pub(super) String);

impl std::fmt::Display for InvalidPattern {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "invalid pattern: {}", self.0)
    }
}

impl std::error::Error for InvalidPattern {}
