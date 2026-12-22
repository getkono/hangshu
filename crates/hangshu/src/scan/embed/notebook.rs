use super::{Context, Scan, Sink};
use crate::{Facts, Issue, Language};

/// A notebook cell's source, one entry per physical line.
#[derive(Default)]
struct Cell {
    text: Vec<u8>,
    lines: Vec<usize>,
}

#[derive(Default)]
struct Collect {
    lines: Vec<(Language, Facts)>,
    issues: Vec<Issue>,
}

impl Sink for Collect {
    fn line(&mut self, language: Language, facts: Facts) {
        self.lines.push((language, facts));
    }

    fn issue(&mut self, issue: Issue) {
        self.issues.push(issue);
    }
}

impl<S: Sink> Scan<'_, S> {
    /// A Jupyter notebook as its tools write it: one line of source per line of JSON. Everything
    /// else in the file is JSON, and counted as code.
    pub(in crate::scan) fn notebook(&mut self) {
        let kernel = field(self.source, b"\"language\"").unwrap_or("python").to_owned();
        let mut language = None;
        let mut cell: Option<Cell> = None;
        while self.at < self.source.len() {
            let end = self.next_newline(self.at);
            let line = self.source[self.at..end].trim_ascii();
            match &mut cell {
                Some(open) if line.starts_with(b"\"") => {
                    unquote(line, &mut open.text);
                    open.lines.push(end);
                    self.at = end + 1;
                    continue;
                }
                Some(_) => {
                    if let (Some(cell), Some(language)) = (cell.take(), language) {
                        self.cell(language, &cell);
                    }
                }
                None => {}
            }
            if let Some(kind) = field(line, b"\"cell_type\"") {
                let name = if kind == "code" { kernel.as_str() } else { kind };
                language = self.embeddable(name);
            }
            let opens = line.starts_with(b"\"source\"") && line.ends_with(b"[");
            cell = (opens && language.is_some()).then(Cell::default);
            self.json_line(end);
        }
        for end in cell.map_or(Vec::new(), |cell| cell.lines) {
            self.json_line(end);
        }
    }

    fn json_line(&mut self, end: usize) {
        self.facts |= Facts::CODE;
        self.newline(end);
        self.at = end + 1;
    }

    fn cell(&mut self, language: Language, cell: &Cell) {
        let mut collect = Collect::default();
        let context = Context {
            registry: self.context.registry,
            docs: self.context.docs,
            pool: self.context.pool,
        };
        let mut child = Scan::new(context, language, &cell.text, &mut collect);
        child.line = self.line;
        child.depth = self.depth + 1;
        child.run();
        if collect.lines.len() != cell.lines.len() {
            return cell.lines.iter().for_each(|&end| self.json_line(end));
        }
        for (&end, (language, facts)) in cell.lines.iter().zip(collect.lines) {
            self.sink.line(language, facts);
            self.line += 1;
            self.line_start = end + 1;
        }
        collect.issues.into_iter().for_each(|issue| self.issue(issue));
        self.facts = self.open;
    }
}

/// The string value of the first `name` in `json`.
fn field<'j>(json: &'j [u8], name: &[u8]) -> Option<&'j str> {
    let at = memchr::memmem::find(json, name)? + name.len();
    let value = json[at..].trim_ascii_start().strip_prefix(b":")?;
    let value = value.trim_ascii_start().strip_prefix(b"\"")?;
    let end = value.iter().position(|&byte| byte == b'"')?;
    std::str::from_utf8(&value[..end]).ok()
}

/// Appends the text of the JSON string on `line`, ended by exactly one newline.
fn unquote(line: &[u8], text: &mut Vec<u8>) {
    let line = line.strip_suffix(b",").unwrap_or(line);
    let line = line.strip_suffix(b"\"").unwrap_or(line);
    let line = line.strip_suffix(b"\\n").unwrap_or(line);
    let mut bytes = line.iter().copied().skip(1);
    while let Some(byte) = bytes.next() {
        match (byte, if byte == b'\\' { bytes.next() } else { None }) {
            (_, Some(b'n')) => text.push(b'\n'),
            (_, Some(b't')) => text.push(b'\t'),
            (_, Some(escaped)) => text.push(escaped),
            (byte, None) => text.push(byte),
        }
    }
    text.push(b'\n');
}
