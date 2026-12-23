//! The cells of a Jupyter notebook, taken out of the JSON that holds them.

use std::ops::Range;

use super::{Context, Sink, machine::Scan};
use crate::{Facts, Language, Registry};

/// Every cell's source, each ended by a newline, one after the other.
#[derive(Debug, Default)]
pub(crate) struct Cells {
    pub(crate) text: Vec<u8>,
    /// Where each cell is, and its `cell_type`.
    cells: Vec<(Range<usize>, String)>,
    kernel: Option<String>,
}

impl Cells {
    /// `None` when `json` is not JSON.
    pub(crate) fn read(json: &[u8]) -> Option<Self> {
        let mut cells = Self::default();
        let mut json = Json { bytes: json, at: 0, depth: 0 };
        cells.notebook(&mut json)?;
        json.peek().is_none().then_some(cells)
    }

    fn notebook(&mut self, json: &mut Json<'_>) -> Option<()> {
        json.members(|json, name| match name {
            "cells" => json.items(|json| self.cell(json)),
            // Before version 4 of the format.
            "worksheets" => json.items(|json| self.notebook(json)),
            "metadata" => json.members(|json, name| match name {
                "kernelspec" | "language_info" => json.members(|json, field| {
                    if (name, field) != ("kernelspec", "language")
                        && (name, field) != ("language_info", "name")
                    {
                        return json.skip();
                    }
                    self.kernel = Some(json.string()?);
                    Some(())
                }),
                _ => json.skip(),
            }),
            _ => json.skip(),
        })
    }

    fn cell(&mut self, json: &mut Json<'_>) -> Option<()> {
        let from = self.text.len();
        let mut kind = String::new();
        json.members(|json, name| {
            match name {
                "cell_type" => kind = json.string()?,
                "source" | "input" if json.peek() == Some(b'[') => {
                    json.items(|json| {
                        self.text.extend(json.string()?.bytes());
                        Some(())
                    })?;
                }
                "source" | "input" => self.text.extend(json.string()?.bytes()),
                _ => json.skip()?,
            }
            Some(())
        })?;
        if self.text.len() > from {
            if !self.text.ends_with(b"\n") {
                self.text.push(b'\n');
            }
            self.cells.push((from..self.text.len(), kind));
        }
        Some(())
    }

    fn language(&self, kind: &str, registry: &Registry) -> Option<Language> {
        match kind {
            "code" => registry.named(self.kernel.as_deref().unwrap_or("python")),
            "raw" => registry.named("Plain Text"),
            kind => registry.named(kind),
        }
    }

    /// Scans each cell as its own language. One in an unknown language is code in `notebook`.
    pub(crate) fn scan<S: Sink>(&self, context: Context<'_>, notebook: Language, sink: &mut S) {
        let Context { registry, docs, pool } = context;
        let mut line = 1;
        for (at, kind) in &self.cells {
            let source = &self.text[at.clone()];
            if let Some(language) = self.language(kind, registry) {
                let context = Context { registry, docs, pool };
                let mut scan = Scan::new(context, language, source, sink);
                scan.line = line;
                line = scan.run();
            } else {
                for row in source.split_inclusive(|&byte| byte == b'\n') {
                    let blank = row.trim_ascii().is_empty();
                    sink.line(notebook, if blank { Facts::BLANK } else { Facts::CODE });
                    line += 1;
                }
            }
        }
    }
}

/// How deep values may nest before this gives up on them.
const MAX_DEPTH: u32 = 128;

struct Json<'a> {
    bytes: &'a [u8],
    at: usize,
    depth: u32,
}

impl Json<'_> {
    /// The next byte that is not whitespace.
    fn peek(&mut self) -> Option<u8> {
        let rest = &self.bytes[self.at..];
        self.at += rest.len() - rest.trim_ascii_start().len();
        self.bytes.get(self.at).copied()
    }

    fn take(&mut self, byte: u8) -> Option<()> {
        (self.peek()? == byte).then(|| self.at += 1)
    }

    fn list(&mut self, close: u8, mut each: impl FnMut(&mut Self) -> Option<()>) -> Option<()> {
        self.at += 1;
        self.depth += 1;
        if self.depth > MAX_DEPTH {
            return None;
        }
        if self.peek()? != close {
            loop {
                each(self)?;
                if self.take(b',').is_none() {
                    break;
                }
            }
        }
        self.depth -= 1;
        self.take(close)
    }

    /// Calls `each` for every value of an array; any other value is passed over.
    fn items(&mut self, each: impl FnMut(&mut Self) -> Option<()>) -> Option<()> {
        if self.peek()? == b'[' { self.list(b']', each) } else { self.skip() }
    }

    /// Calls `each` at the value of every member of an object; any other value is passed over.
    fn members(&mut self, mut each: impl FnMut(&mut Self, &str) -> Option<()>) -> Option<()> {
        if self.peek()? != b'{' {
            return self.skip();
        }
        self.list(b'}', |json| {
            let name = json.string()?;
            json.take(b':')?;
            each(json, &name)
        })
    }

    fn skip(&mut self) -> Option<()> {
        match self.peek()? {
            b'{' => self.members(|json, _| json.skip()),
            b'[' => self.list(b']', Self::skip),
            b'"' => self.raw_string().map(drop),
            _ => {
                let word = |byte: &&u8| byte.is_ascii_alphanumeric() || b"+-.".contains(byte);
                let length = self.bytes[self.at..].iter().take_while(word).count();
                self.at += length;
                (length > 0).then_some(())
            }
        }
    }

    /// The bytes between the quotes, as they are.
    fn raw_string(&mut self) -> Option<Range<usize>> {
        self.take(b'"')?;
        let from = self.at;
        loop {
            self.at += memchr::memchr2(b'"', b'\\', self.bytes.get(self.at..)?)?;
            if self.bytes[self.at] == b'"' {
                self.at += 1;
                return Some(from..self.at - 1);
            }
            self.at += 2;
        }
    }

    fn string(&mut self) -> Option<String> {
        let at = self.raw_string()?;
        let raw = String::from_utf8_lossy(&self.bytes[at]);
        let mut text = String::with_capacity(raw.len());
        let mut rest = &*raw;
        while let Some((before, after)) = rest.split_once('\\') {
            text.push_str(before);
            let escaped = after.chars().next()?;
            rest = &after[escaped.len_utf8()..];
            text.push(match escaped {
                'n' => '\n',
                't' => '\t',
                'r' => '\r',
                'b' => '\u{8}',
                'f' => '\u{c}',
                'u' => {
                    let code = u32::from_str_radix(rest.get(..4)?, 16).ok()?;
                    rest = &rest[4..];
                    // Half of a pair. Which character it is does not change what the line holds.
                    char::from_u32(code).unwrap_or(char::REPLACEMENT_CHARACTER)
                }
                other => other,
            });
        }
        text.push_str(rest);
        Some(text)
    }
}
