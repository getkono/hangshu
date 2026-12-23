//! Turns source bytes into one set of [`Facts`] per physical line.

mod cells;
mod comment;
mod embed;
mod heredoc;
mod literal;
mod machine;
#[cfg(test)]
mod properties;
mod string;
#[cfg(test)]
mod tests;

pub(crate) use cells::Cells;

use crate::{Facts, Issue, Language, Registry, simd::Masks};

/// Where a scan delivers what it finds, in order.
pub(crate) trait Sink {
    fn line(&mut self, language: Language, facts: Facts);
    fn issue(&mut self, issue: Issue);
    /// `at` is a comment, or the inside of a string or character literal.
    fn hidden(&mut self, _at: std::ops::Range<usize>) {}
}

pub(crate) struct Context<'a> {
    pub(crate) registry: &'a Registry,
    /// The language doc comments are filed under, if not their own.
    pub(crate) docs: Option<Language>,
    /// Mask buffers to reuse; one is taken per level of embedding.
    pub(crate) pool: &'a mut Vec<Vec<Masks>>,
}

pub(crate) fn scan<S: Sink>(context: Context<'_>, language: Language, source: &[u8], sink: &mut S) {
    machine::Scan::new(context, language, source, sink).run();
}
