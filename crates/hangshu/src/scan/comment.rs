use super::{
    Sink,
    machine::{Found, Scan},
};
use crate::{
    Facts, Issue,
    language::{At, Escape, Token},
};

impl<S: Sink> Scan<'_, S> {
    /// Accounts for `token`'s opener, and returns what its lines hold.
    fn comment(&mut self, token: &Token, found: Found) -> Facts {
        self.code_to(found.start);
        self.at = found.end;
        let doc = if token.doc { Facts::DOC } else { Facts::NONE };
        self.facts |= Facts::COMMENT | doc;
        Facts::COMMENT | doc
    }

    pub(super) fn line_comment(&mut self, token: &Token, found: Found) {
        let facts = self.comment(token, found);
        loop {
            self.at = self.next_newline(self.at);
            let more = token.spliced && self.is_spliced(self.at, Escape::Byte(b'\\'));
            if !more || self.at == self.source.len() {
                break;
            }
            let open = std::mem::replace(&mut self.open, facts);
            self.newline(self.at);
            self.open = open;
            self.at += 1;
        }
        self.sink.hidden(found.start..self.at);
    }

    pub(super) fn block_comment(
        &mut self,
        token: &Token,
        found: Found,
        close: &str,
        nest: Option<&str>,
    ) {
        let line = self.line;
        let facts = self.comment(token, found);
        let open = std::mem::replace(&mut self.open, facts);
        let mut depth = 1;
        while depth > 0 {
            let at = self.next_event(self.at);
            if at == self.source.len() {
                self.at = at;
                self.issue(Issue::UnterminatedComment { line });
                break;
            }
            self.at = at + 1;
            if self.source[at] == b'\n' {
                self.newline(at);
            } else if let Some(nest) = nest.filter(|nest| self.follows(at, nest))
                && self.may_end(token.at, at, nest)
            {
                depth += 1;
                self.at = at + nest.len();
            } else if self.follows(at, close) && self.may_end(token.at, at, close) {
                depth -= 1;
                self.at = at + close.len();
            }
        }
        if token.at == At::LineStart {
            self.at = self.next_newline(self.at);
        }
        self.open = open;
        self.sink.hidden(found.start..self.at);
    }

    fn may_end(&self, opened: At, at: usize, close: &str) -> bool {
        match opened {
            At::LineStart | At::AloneOnLine => self.may_start(opened, at, at + close.len()),
            _ => true,
        }
    }
}
