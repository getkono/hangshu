use super::{Scan, Sink};
use crate::{Issue, language::Token, scan::machine::Found};

const QUOTES: [Token; 2] = [
    Token::string("\"", "\"").multiline().lenient(),
    Token::string("'", "'").multiline().lenient(),
];

impl<S: Sink> Scan<'_, S> {
    /// Reads a tag, and after an opening one in `embeds`, its element.
    pub(in crate::scan) fn tag(&mut self, at: usize, embeds: &[(&str, &str)]) -> bool {
        let first = self.byte(at + 1);
        if !first.is_ascii_alphabetic() && !matches!(first, b'/' | b'!' | b'?') {
            return false;
        }
        self.code_to(at + 1);
        let end = loop {
            let next = self.next_event(self.at);
            let quote = match self.byte(next) {
                b'>' if next < self.source.len() => break next,
                b'\n' if next < self.source.len() => {
                    self.code_to(next);
                    self.newline(next);
                    self.at = next + 1;
                    continue;
                }
                b'"' => &QUOTES[0],
                b'\'' => &QUOTES[1],
                // Not a tag after all, or one never closed.
                b'<' | b'\n' => {
                    self.code_to(next);
                    return true;
                }
                _ => {
                    self.code_to(next + 1);
                    continue;
                }
            };
            self.code_to(next);
            if self.last.checked_sub(1).is_some_and(|last| self.source[last] == b'=') {
                self.string(quote, Found { start: next, end: next + 1, fill: 0 });
            } else {
                self.code_to(next + 1);
            }
        };
        self.code_to(end + 1);
        let tag = &self.source[at + 1..end];
        let name = tag.iter().take_while(|byte| byte.is_ascii_alphanumeric()).count();
        let named = |name_of: &str| tag[..name].eq_ignore_ascii_case(name_of.as_bytes());
        if let Some((name, default)) = embeds.iter().find(|(name, _)| named(name))
            && !tag.ends_with(b"/")
        {
            self.element(name, tag, default);
        }
        true
    }

    fn element(&mut self, name: &str, tag: &[u8], default: &str) {
        let line = self.line;
        let close = memchr::memmem::find_iter(&self.source[self.at..], "</")
            .map(|at| self.at + at)
            .find(|at| {
                let from = at + 2;
                let text = self.source.get(from..from + name.len());
                text.is_some_and(|text| text.eq_ignore_ascii_case(name.as_bytes()))
                    && !self.byte(from + name.len()).is_ascii_alphanumeric()
            });
        let Some(close) = close else {
            return self.issue(Issue::UnterminatedEmbed { line });
        };
        let tag = String::from_utf8_lossy(tag).to_ascii_lowercase();
        let written = attribute(&tag, "lang").or_else(|| attribute(&tag, "type"));
        let language = match written {
            Some(value) => self.embeddable(language_of(value)),
            None => self.embeddable(default),
        };
        match language {
            Some(language) => self.between(language, self.at, close),
            None => self.code_lines_to(close),
        }
    }

    fn code_lines_to(&mut self, to: usize) {
        while self.next_newline(self.at) < to {
            let at = self.next_newline(self.at);
            self.code_to(at);
            self.newline(at);
            self.at = at + 1;
        }
        self.code_to(to);
    }
}

fn attribute<'t>(tag: &'t str, name: &str) -> Option<&'t str> {
    tag.match_indices(name).find_map(|(at, _)| {
        let value = tag[at + name.len()..].trim_start().strip_prefix('=')?.trim_start();
        let spaced = tag[..at].ends_with(|c: char| c.is_ascii_whitespace());
        let quote = value.chars().next().filter(|c| matches!(c, '"' | '\''));
        let value = value.trim_start_matches(['"', '\'']);
        let end = match quote {
            Some(quote) => value.find(quote),
            None => value.find(|c: char| c.is_whitespace()),
        };
        spaced.then(|| &value[..end.unwrap_or(value.len())])
    })
}

/// The language a `lang` or MIME `type` value names.
fn language_of(value: &str) -> &str {
    match value.trim() {
        "" | "module" | "text/babel" => "javascript",
        "importmap" | "speculationrules" => "json",
        "text/template" | "text/html" | "text/ng-template" => "html",
        value => {
            let kind = value.rsplit(['/', '+']).next().unwrap_or(value);
            let kind = kind.split(';').next().unwrap_or(kind);
            kind.strip_prefix("x-").unwrap_or(kind)
        }
    }
}
