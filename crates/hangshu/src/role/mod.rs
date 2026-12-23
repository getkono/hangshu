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

/// A run of lines, 1-based and inclusive.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Region {
    first: u32,
    last: u32,
    roles: Roles,
}

/// What one file's path and text say about it.
#[derive(Debug, Default)]
pub(crate) struct Found {
    pub(crate) whole: Roles,
    pub(crate) regions: Vec<Region>,
    pub(crate) generated: Option<Generated>,
    pub(crate) test_modules: Vec<PathBuf>,
    pub(crate) issues: Vec<Issue>,
}

impl Found {
    pub(crate) fn roles(&self, line: u32) -> Roles {
        if self.regions.is_empty() {
            return self.whole;
        }
        let holding =
            self.regions.iter().filter(|region| (region.first..=region.last).contains(&line));
        holding.fold(self.whole, |roles, region| roles | region.roles)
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
