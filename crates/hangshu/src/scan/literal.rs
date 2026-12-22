use super::{
    Sink,
    heredoc::MAX_MISSES,
    machine::{Found, Scan, is_word},
};
use crate::Facts;

/// The longest escape a character literal holds, as in `'\u{10ffff}'`.
const MAX_ESCAPE: usize = 12;

impl<S: Sink> Scan<'_, S> {
    /// Reads `'x'` or `'\n'`. Any other quote is code: a lifetime, a digit separator, a prime.
    pub(super) fn char(&mut self, at: usize, primed: bool) -> bool {
        let ends_value = |byte| is_word(byte) || matches!(byte, b')' | b']' | b'}' | b'\'' | b'.');
        if primed && self.before(at).is_some_and(ends_value) {
            return false;
        }
        let inside = &self.source[at + 1..];
        let length = match inside.first() {
            Some(b'\\') => {
                let escape = inside.iter().take(MAX_ESCAPE + 1).skip(2);
                escape.take_while(|&&byte| byte != b'\'' && byte != b'\n').count() + 2
            }
            Some(b'\'' | b'\n') | None => return false,
            Some(&first) => match first.leading_ones() {
                0 => 1,
                bytes => bytes as usize,
            },
        };
        if inside.get(length) != Some(&b'\'') || inside[..length].contains(&b'\n') {
            return false;
        }
        let end = at + length + 2;
        self.code_to(end);
        self.facts |= Facts::STRING;
        self.sink.hidden(at + 1..end - 1);
        true
    }

    /// Reads `q(…)` or `s/…/…/`. An operator without its parts is a name, and left as code.
    pub(super) fn quoted(&mut self, found: Found, parts: u8) -> bool {
        let named = |byte| is_word(byte) || b"$@%&*->:\\".contains(&byte);
        let ends_name = self.before(found.start).is_some_and(named);
        if ends_name || self.misses >= MAX_MISSES {
            return false;
        }
        let mut end = found.end;
        for part in 0..parts {
            if part == 0 || self.brackets(end - 1).is_some() {
                let space = self.source[end..].iter().take_while(|byte| byte.is_ascii_whitespace());
                let space = space.count();
                if space > 0 && self.brackets(end + space).is_none() {
                    return false;
                }
                end += space;
            } else {
                end -= 1;
            }
            // `~S"""` leads a longer string.
            if !b"/|!#{([<~@%+^&*'\"".contains(&self.byte(end)) || self.follows(end, "\"\"\"") {
                return false;
            }
            let Some(closed) = self.delimited_end(end) else {
                self.misses += 1;
                return false;
            };
            end = closed;
        }
        self.code_to(found.end);
        self.facts |= Facts::STRING;
        self.lines_to(found.end, end, Facts::STRING);
        self.at = end;
        self.last = end;
        self.sink.hidden(found.end..end);
        true
    }

    /// The bracket that pairs with the one at `at`, whichever that is.
    fn brackets(&self, at: usize) -> Option<u8> {
        let pairs = b"(){}[]<>";
        pairs.iter().position(|&byte| byte == self.byte(at)).map(|found| pairs[found ^ 1])
    }

    /// One past the delimiter that closes the one at `open`.
    fn delimited_end(&self, open: usize) -> Option<usize> {
        let (opener, closer) = (self.byte(open), self.brackets(open).unwrap_or(self.byte(open)));
        let (mut at, mut depth) = (open + 1, 1);
        while depth > 0 {
            let byte = *self.source.get(at)?;
            if byte == b'\\' {
                at += 1;
            } else if byte == closer {
                depth -= 1;
            } else if byte == opener {
                depth += 1;
            }
            at += 1;
        }
        Some(at)
    }

    /// Reads `/…/` where a value may start. A slash that closes nowhere on its line divides.
    pub(super) fn regex(&mut self, at: usize, after: &[&str]) -> bool {
        let last = self.ink(self.at, at).map_or(self.last, |ink| ink + 1);
        let before = &self.source[..last];
        let may_start = match before.last() {
            None => true,
            Some(&byte) if is_word(byte) => {
                let word = before.iter().rev().take_while(|&&byte| is_word(byte)).count();
                after.iter().any(|keyword| keyword.as_bytes() == &before[last - word..])
            }
            Some(b'>') => before.ends_with(b"=>"),
            Some(byte) => !b")]}\"'`<$@/".contains(byte),
        };
        if !may_start {
            return false;
        }
        let (mut end, mut class) = (at + 1, false);
        loop {
            match self.byte(end) {
                b'\n' => return false,
                b'\\' if self.byte(end + 1) != b'\n' => end += 1,
                b'[' => class = true,
                b']' => class = false,
                b'/' if !class => break,
                _ => {}
            }
            end += 1;
        }
        self.code_to(end + 1);
        self.sink.hidden(at + 1..end);
        true
    }
}
