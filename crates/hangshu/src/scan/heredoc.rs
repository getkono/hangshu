use super::{
    Sink,
    machine::{Scan, is_word},
};
use crate::{Facts, language::Heredoc};

/// How many searches to the end of the file may fail before such openers are left as code.
pub(super) const MAX_MISSES: u32 = 64;

/// A here-document waiting for its opener's line to end.
pub(super) struct Body {
    /// Where the closing word's line starts.
    last_line: usize,
    /// One past the closing word.
    end: usize,
}

impl<S: Sink> Scan<'_, S> {
    /// Reads `<<WORD`. One whose closing word never comes is an operator, and left as code.
    pub(super) fn heredoc(&mut self, at: usize, style: Heredoc) -> bool {
        if self.misses >= MAX_MISSES || self.before(at) == Some(b'<') {
            return false;
        }
        let mut next = at + if style == Heredoc::Php { 3 } else { 2 };
        let sigil = self.byte(next);
        let indented = match style {
            Heredoc::Shell => sigil == b'-',
            Heredoc::Ruby => matches!(sigil, b'-' | b'~'),
            Heredoc::Php => false,
        };
        next += usize::from(indented);
        while style != Heredoc::Ruby && matches!(self.byte(next), b' ' | b'\t') {
            next += 1;
        }
        let quote = self.byte(next);
        let quoted = matches!(quote, b'\'' | b'"') || (quote == b'\\' && style == Heredoc::Shell);
        next += usize::from(quoted);
        let word = self.source[next.min(self.source.len())..].iter();
        let word = next..next + word.take_while(|&&byte| is_word(byte)).count();
        let first = self.byte(word.start);
        let plain = match style {
            Heredoc::Ruby if !indented => first.is_ascii_uppercase() || first == b'_',
            _ => !first.is_ascii_digit(),
        };
        if word.is_empty() || !(quoted || plain) {
            return false;
        }
        let from = self.bodies.last().map_or(word.end, |body| body.end);
        let Some(body) = self.heredoc_end(from, word.clone(), style, indented) else {
            self.misses += 1;
            return false;
        };
        self.bodies.push(body);
        self.code_to(word.end + usize::from(quoted && self.byte(word.end) == quote));
        true
    }

    fn heredoc_end(
        &self,
        from: usize,
        word: std::ops::Range<usize>,
        style: Heredoc,
        indented: bool,
    ) -> Option<Body> {
        let mut start = self.next_newline(from) + 1;
        let word = &self.source[word];
        while start < self.source.len() {
            let line_end = self.next_newline(start);
            let line = &self.source[start..line_end];
            let trimmed = match style {
                Heredoc::Shell if indented => line.trim_ascii_start(),
                Heredoc::Ruby if indented => line.trim_ascii_start(),
                Heredoc::Php => line.trim_ascii_start(),
                _ => line,
            };
            if let Some(rest) = trimmed.strip_prefix(word) {
                let ended = match style {
                    Heredoc::Php => !rest.first().copied().is_some_and(is_word),
                    _ => rest.trim_ascii_end().is_empty(),
                };
                if ended {
                    return Some(Body { last_line: start, end: line_end - rest.len() });
                }
            }
            start = line_end + 1;
        }
        None
    }

    /// Consumes the bodies whose openers sat on the line that just ended.
    pub(super) fn heredoc_bodies(&mut self) {
        let mut after_another = false;
        for body in std::mem::take(&mut self.bodies) {
            // A string opened on the same line ran past this one.
            if body.last_line < self.at {
                continue;
            }
            if std::mem::replace(&mut after_another, true) {
                let end = self.next_newline(self.at);
                self.newline(end);
                self.at = end + 1;
            }
            let start = self.at;
            self.facts |= Facts::STRING;
            self.lines_to(start, body.last_line, Facts::STRING);
            self.at = body.end;
            self.last = body.end;
            self.sink.hidden(start..body.end);
        }
    }
}
