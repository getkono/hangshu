use super::{
    Sink,
    machine::{Found, Scan},
};
use crate::{
    Facts, Issue,
    language::{Escape, Hole, Shape, Token},
};

const MAX_HOLES: u32 = 32;

impl<S: Sink> Scan<'_, S> {
    pub(super) fn string(&mut self, token: &Token, found: Found) {
        let Shape::Str { close, escape, multiline, hole, greedy } = token.shape else { return };
        let line = self.line;
        self.code_to(found.start);
        let facts =
            if token.doc && (!token.documents_as_statement() || self.is_statement(found.start)) {
                Facts::STRING | Facts::DOC
            } else {
                Facts::STRING
            };
        self.facts |= facts;
        self.at = found.end;
        let open = std::mem::replace(&mut self.open, facts);
        loop {
            let at = self.next_event(self.at);
            let ended = at == self.source.len();
            if ended || self.source[at] == b'\n' {
                self.at = at;
                if close == "\n" {
                    break;
                }
                // A closer that must start its line, as a here-string's.
                if close.starts_with('\n') && self.follows(at, close) {
                    self.newline(at);
                    self.at = at + close.len();
                    break;
                }
                if ended || !(multiline || self.is_spliced(at, escape)) {
                    if !token.lenient {
                        self.issue(Issue::UnterminatedString { line });
                    }
                    break;
                }
                self.newline(at);
                self.at = at + 1;
                continue;
            }
            self.at = at + 1;
            if let Escape::Byte(escape) = escape
                && self.source[at] == escape
            {
                self.at += usize::from(!matches!(self.byte(at + 1), b'\r' | b'\n'));
            } else if let Some(hole) = hole.filter(|hole| self.follows(at, hole.open)) {
                self.hole(at, hole);
            } else if self.follows(at, close) {
                self.at = at + close.len();
                if matches!(escape, Escape::Doubled) && self.follows(self.at, close) {
                    self.at += close.len();
                    continue;
                }
                while greedy && self.byte(self.at) == close.as_bytes()[0] {
                    self.at += 1;
                }
                break;
            }
        }
        self.open = open;
        self.last = self.at;
        self.sink.hidden(found.end..self.at.saturating_sub(close.len()));
    }

    /// Code inside a string. The opener, doubled, stands for itself.
    fn hole(&mut self, at: usize, hole: Hole) {
        self.at = at + hole.open.len();
        if hole.open.len() == 1 && self.follows(self.at, hole.open) {
            self.at += 1;
        } else if self.holes < MAX_HOLES {
            self.holes += 1;
            let (open, brackets) = (std::mem::take(&mut self.open), self.brackets);
            self.code(Some(hole));
            self.brackets = brackets;
            self.open = open;
            self.facts |= open;
            self.holes -= 1;
            self.at = (self.at + 1).min(self.source.len());
        }
    }

    /// Whether a string starting at `at` is a statement of its own, so documentation.
    fn is_statement(&self, at: usize) -> bool {
        let continues =
            self.last.checked_sub(1).is_some_and(|last| b"\\=".contains(&self.source[last]));
        self.brackets == 0 && !continues && self.ink(self.line_start, at).is_none()
    }

    /// A construct that ends at the exact bytes `close`, whatever comes before them.
    pub(super) fn fenced(&mut self, found: Found, close: &[u8], facts: Facts) {
        let line = self.line;
        self.code_to(found.start);
        self.facts |= facts;
        let end = memchr::memmem::find(&self.source[found.end..], close);
        if end.is_none() {
            self.issue(if facts.has(Facts::COMMENT) {
                Issue::UnterminatedComment { line }
            } else {
                Issue::UnterminatedString { line }
            });
        }
        let end = end.map_or(self.source.len(), |end| found.end + end + close.len());
        self.lines_to(found.end, end, facts);
        self.at = end;
        if facts.has(Facts::STRING) {
            self.last = end;
        }
        self.sink.hidden(found.end..end);
    }

    /// Ends every line in `from..to`, all of them inside something that holds `facts`.
    pub(super) fn lines_to(&mut self, from: usize, to: usize, facts: Facts) {
        let open = std::mem::replace(&mut self.open, facts);
        let mut at = self.next_newline(from);
        while at < to {
            self.newline(at);
            at = self.next_newline(at + 1);
        }
        self.open = open;
    }
}
