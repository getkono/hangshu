//! What code is for: tests, benchmarks and examples, by path and by syntax; and generated files.

mod attribute;
mod generated;
#[cfg(feature = "walk")]
mod git_attributes;
mod items;
mod paths;
#[cfg(test)]
mod tests;

use std::path::{Path, PathBuf};

pub use generated::Generated;
#[cfg(feature = "walk")]
pub(crate) use git_attributes::{GitAttributes, read as read_git_attributes};

use crate::{Facts, Issue, Language, Roles, scan::Sink};

/// What one file's path and text say about it.
#[derive(Debug, Default)]
pub(crate) struct Found {
    pub(crate) whole: Roles,
    /// What each line is beyond that, if any line is.
    pub(crate) lines: Vec<Roles>,
    pub(crate) generated: Option<Generated>,
    pub(crate) test_modules: Vec<PathBuf>,
}

impl Found {
    pub(crate) fn roles(&self, line: u32) -> Roles {
        let roles = self.lines.get(line as usize - 1);
        roles.map_or(self.whole, |&roles| self.whole | roles)
    }

    /// The last line of those from `line` on that all have its roles.
    pub(crate) fn same_until(&self, line: u32) -> u32 {
        let lines = self.lines.get(line as usize - 1..).unwrap_or_default();
        let same = lines.iter().take_while(|&&roles| roles == lines[0]).count();
        if same == lines.len() && lines.last().is_none_or(|roles| roles.is_empty()) {
            return u32::MAX;
        }
        u32::try_from(line as usize + same - 1).unwrap_or(u32::MAX)
    }
}

/// The text with everything inside comments and strings blanked out, and what each line holds.
pub(crate) struct Outline {
    code: Vec<u8>,
    lines: Vec<Facts>,
}

impl Sink for Outline {
    fn line(&mut self, _: Language, facts: Facts) {
        self.lines.push(facts);
    }

    fn issue(&mut self, _: Issue) {}

    fn hidden(&mut self, at: std::ops::Range<usize>) {
        if let Some(hidden) = self.code.get_mut(at) {
            hidden.iter_mut().filter(|byte| **byte != b'\n').for_each(|byte| *byte = b' ');
        }
    }
}

/// `scan` runs the scanner over `text`; it is only called for text that needs it.
pub(crate) fn find(
    language: Language,
    path: &Path,
    below: &Path,
    text: &[u8],
    scan: impl Fn(&mut Outline),
) -> Found {
    let name = language.name();
    let read = items::Reader::of(name);
    let mut found = Found {
        whole: paths::roles(below, read.is_some()),
        generated: generated::by_text(language, path, text),
        ..Found::default()
    };
    if items::has_test_annotation(name, text) {
        found.whole |= Roles::TEST;
    }
    if let Some(reader) =
        read.filter(|reader| !found.whole.has(Roles::TEST) && reader.applies(text))
    {
        let mut outline = Outline { code: text.to_vec(), lines: Vec::new() };
        scan(&mut outline);
        reader.read(&outline, text, path, &mut found);
    }
    found
}
