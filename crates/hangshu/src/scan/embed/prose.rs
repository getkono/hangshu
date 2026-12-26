use super::{Scan, Sink};
use crate::{Facts, Issue};

impl<S: Sink> Scan<'_, S> {
    /// Text all the way through.
    pub(in crate::scan) fn text(&mut self) {
        self.plain_lines(Facts::COMMENT);
        while self.at < self.source.len() {
            self.text_line(self.next_newline(self.at));
            self.plain_lines(Facts::COMMENT);
        }
    }

    /// Text, whose fenced blocks and front matter are other languages.
    pub(in crate::scan) fn prose(&mut self) {
        self.front_matter();
        loop {
            self.plain_lines(Facts::COMMENT);
            if self.at >= self.source.len() {
                break;
            }
            let end = self.next_newline(self.at);
            let fence = Fence::open(&self.source[self.at..end]);
            self.text_line(end);
            if let Some(fence) = fence {
                self.fence(&fence);
            }
        }
    }

    fn front_matter(&mut self) {
        let end = self.next_newline(0);
        let marker = self.source[..end].trim_ascii_end();
        let language = match marker {
            b"---" => "yaml",
            b"+++" => "toml",
            _ => return,
        };
        let Some(language) = self.embeddable(language) else { return };
        let mut start = end + 1;
        while start < self.source.len() {
            let line_end = self.next_newline(start);
            if self.source[start..line_end].trim_ascii_end() == marker {
                self.text_line(end);
                self.child(language, end + 1, start);
                return self.text_line(line_end);
            }
            start = line_end + 1;
        }
    }

    /// The lines after a fence's opener, up to its closer or the end of the text.
    fn fence(&mut self, fence: &Fence) {
        let (from, line) = (self.at, self.line - 1);
        let mut start = from;
        while start < self.source.len() {
            let end = self.next_newline(start);
            if fence.closes(&self.source[start..end]) {
                break;
            }
            start = end + 1;
        }
        let start = start.min(self.source.len());
        if let Some(language) = self.embeddable(&fence.language)
            && from < start
        {
            self.child(language, from, start);
        } else {
            self.facts = Facts::NONE;
            while self.at < start {
                self.text_line(self.next_newline(self.at));
            }
        }
        if start < self.source.len() {
            self.text_line(self.next_newline(start));
        } else {
            self.issue(Issue::UnterminatedEmbed { line });
        }
    }
}

struct Fence {
    marker: u8,
    length: usize,
    language: String,
}

impl Fence {
    fn open(line: &[u8]) -> Option<Self> {
        let line = line.trim_ascii();
        let marker = *line.first().filter(|&&byte| matches!(byte, b'`' | b'~'))?;
        let length = line.iter().take_while(|&&byte| byte == marker).count();
        let info = &line[length..];
        if length < 3 || (marker == b'`' && info.contains(&b'`')) {
            return None;
        }
        let info = String::from_utf8_lossy(info);
        let word = info.trim_start_matches(|c: char| c.is_whitespace() || matches!(c, '{' | '.'));
        let end = word.find(|c: char| c.is_whitespace() || matches!(c, ',' | '{' | '}' | ':'));
        let language = word[..end.unwrap_or(word.len())].to_owned();
        Some(Self { marker, length, language })
    }

    fn closes(&self, line: &[u8]) -> bool {
        let line = line.trim_ascii();
        line.len() >= self.length && line.iter().all(|&byte| byte == self.marker)
    }
}
