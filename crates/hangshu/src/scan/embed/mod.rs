//! Other languages inside a file. A block's lines are those strictly between the lines that hold
//! its markers; the marker lines belong to the language around it.

mod markup;
mod notebook;
mod prose;

use memchr::memmem;

use super::{
    Context, Sink,
    machine::{Found, Scan},
};
use crate::{
    Facts, Issue, Language,
    language::{At, Token},
};

const MAX_DEPTH: u32 = 8;

impl<S: Sink> Scan<'_, S> {
    /// The language `name` names, unless nesting has gone too deep to follow.
    fn embeddable(&self, name: &str) -> Option<Language> {
        self.context.registry.named(name).filter(|_| self.depth < MAX_DEPTH)
    }

    /// Scans `from..to`, whole lines, as `language`.
    fn child(&mut self, language: Language, from: usize, to: usize) {
        let context = Context {
            registry: self.context.registry,
            docs: self.context.docs,
            pool: self.context.pool,
        };
        let mut child = Scan::new(context, language, &self.source[from..to], self.sink);
        child.line = self.line;
        child.depth = self.depth + 1;
        self.line = child.run();
        self.line_start = to;
        self.at = to;
        self.facts = self.open;
    }

    /// Hands the whole lines between `from` and `to` to `language`; the rest stays code here.
    fn between(&mut self, language: Language, from: usize, to: usize) {
        let first = self.next_newline(from) + 1;
        if first <= to {
            self.code_to(first - 1);
            self.newline(first - 1);
            self.at = first;
            let last = match memchr::memrchr(b'\n', &self.source[..to]) {
                Some(at) if to < self.source.len() => at + 1,
                _ => to,
            };
            if first < last {
                self.child(language, first, last);
            }
        }
        self.code_to(to);
    }

    pub(super) fn embed(
        &mut self,
        token: &Token,
        found: Found,
        close: &str,
        language: &str,
        optional: bool,
    ) -> bool {
        let Some(language) = self.embeddable(language) else { return false };
        let source = self.source;
        let mut closers = memmem::find_iter(&source[found.end..], close).map(|at| found.end + at);
        let end = if token.at == At::FileStart {
            closers.find(|&at| source[at - 1] == b'\n')
        } else {
            closers.find(|&at| !source[at..].starts_with(b"<?xml"))
        };
        if end.is_none() && !optional {
            self.issue(Issue::UnterminatedEmbed { line: self.line });
            return false;
        }
        self.between(language, found.end, end.unwrap_or(source.len()));
        self.code_to(end.map_or(source.len(), |end| end + close.len()));
        true
    }

    /// Scans what comes before the first `open` as `language`.
    pub(super) fn outside(&mut self, language: &str, open: &str) {
        let Some(language) = self.embeddable(language) else { return };
        let mut openers = memmem::find_iter(self.source, open);
        if self.at > 0 && self.at < self.source.len() {
            self.newline(self.at);
            self.at += 1;
        }
        let first = openers.find(|&at| !self.source[at..].starts_with(b"<?xml"));
        let to = first.map_or(self.source.len(), |at| {
            memchr::memrchr(b'\n', &self.source[..at]).map_or(0, |at| at + 1)
        });
        if to > self.at {
            self.child(language, self.at, to);
        }
    }

    /// Ends the line at `at` as text.
    fn text_line(&mut self, at: usize) {
        if self.ink(self.line_start, at).is_some() {
            self.facts |= Facts::COMMENT;
        }
        self.newline(at);
        self.at = at + 1;
    }
}
