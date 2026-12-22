//! Finds the items that syntax marks as tests, in source whose strings and comments are blanked.

use std::path::Path;

use memchr::memmem;

use super::{Found, Outline, Region, attribute};
use crate::{Facts, Roles};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Reader {
    Rust,
    /// Blocks led by this keyword.
    Blocks(&'static str),
}

/// Annotations that make a whole file test code.
pub(super) fn has_test_annotation(language: &str, text: &[u8]) -> bool {
    let annotations: &[&str] = match language {
        "Java" | "Kotlin" | "Groovy" | "Scala" => &["@Test", "@ParameterizedTest"],
        "C#" => &[
            "[Test]",
            "[TestFixture",
            "[TestCase",
            "[Fact",
            "[Theory",
            "[TestMethod",
            "[UnityTest",
        ],
        _ => return false,
    };
    annotations.iter().any(|annotation| {
        memmem::find_iter(text, annotation).any(|at| {
            let end = text.get(at + annotation.len()).copied().unwrap_or(b'\n');
            let line = memchr::memrchr(b'\n', &text[..at]).map_or(0, |newline| newline + 1);
            text[line..at].trim_ascii().is_empty() && !end.is_ascii_alphanumeric()
        })
    })
}

impl Reader {
    pub(super) fn of(language: &str) -> Option<Self> {
        match language {
            "Rust" => Some(Self::Rust),
            "Zig" => Some(Self::Blocks("test")),
            "D" => Some(Self::Blocks("unittest")),
            _ => None,
        }
    }

    /// Whether `text` holds any word this looks for.
    pub(super) fn applies(self, text: &[u8]) -> bool {
        let words: &[&str] = match self {
            Self::Rust => &["test", "quickcheck", "#[bench"],
            Self::Blocks(_) => &["test"],
        };
        words.iter().any(|word| memmem::find(text, word.as_bytes()).is_some())
    }

    pub(super) fn read(self, outline: &Outline, text: &[u8], path: &Path, found: &mut Found) {
        let source = Source::new(outline, text);
        match self {
            Self::Rust => source.rust(path, found),
            Self::Blocks(keyword) => source.blocks(keyword, found),
        }
    }
}

struct Source<'a> {
    code: &'a [u8],
    text: &'a [u8],
    facts: &'a [Facts],
    /// Where each line starts.
    starts: Vec<usize>,
}

/// Attributes seen since the last item.
struct Pending {
    start: usize,
    roles: Roles,
    elsewhere: bool,
}

impl<'a> Source<'a> {
    fn new(outline: &'a Outline, text: &'a [u8]) -> Self {
        let newlines = memchr::memchr_iter(b'\n', text).map(|at| at + 1);
        let starts = std::iter::once(0).chain(newlines).collect();
        Self { code: &outline.code, text, facts: &outline.lines, starts }
    }

    fn line(&self, at: usize) -> usize {
        self.starts.partition_point(|&start| start <= at)
    }

    /// The lines from `start` to `end`, with the comments directly above them.
    fn region(&self, start: usize, end: usize, roles: Roles) -> Region {
        let mut first = self.line(start);
        while first > 1 {
            let above = self.facts[first - 2];
            let line = self.text[self.starts[first - 2]..].trim_ascii_start();
            let about_parent = line.starts_with(b"//!") || line.starts_with(b"/*!");
            if !above.has(Facts::COMMENT) || above.has(Facts::CODE) || about_parent {
                break;
            }
            first -= 1;
        }
        let number = |line| u32::try_from(line).unwrap_or(u32::MAX);
        Region { first: number(first), last: number(self.line(end)), roles }
    }

    fn skip_space(&self, at: usize) -> usize {
        at + self.code[at..].iter().take_while(|byte| byte.is_ascii_whitespace()).count()
    }

    fn word(&self, at: usize) -> &'a str {
        let word = |byte: &&u8| byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'#');
        let length = self.code[at..].iter().take_while(word).count();
        std::str::from_utf8(&self.code[at..at + length]).unwrap_or("")
    }

    /// The bracket that closes the one at `open`.
    fn matching(&self, open: usize) -> Option<usize> {
        let mut depth = 0;
        (open..self.code.len()).find(|&at| {
            depth += match self.code[at] {
                b'(' | b'[' | b'{' => 1,
                b')' | b']' | b'}' => -1,
                _ => 0,
            };
            depth == 0
        })
    }

    fn rust(&self, path: &Path, found: &mut Found) {
        let mut at = 0;
        let mut pending: Option<Pending> = None;
        // Where the item around each open brace started, and where the current one did.
        let mut around: Vec<usize> = Vec::new();
        let mut item = 0;
        while at < self.code.len() {
            at = self.skip_space(at);
            let Some(&byte) = self.code.get(at) else { break };
            let inner = byte == b'#' && self.code.get(at + 1) == Some(&b'!');
            let bracket = self.skip_space((at + 1 + usize::from(inner)).min(self.code.len()));
            if byte == b'#'
                && self.code.get(bracket) == Some(&b'[')
                && let Some(end) = self.matching(bracket)
            {
                let body = String::from_utf8_lossy(&self.code[bracket + 1..end]);
                let roles = attribute::roles(&body);
                if !inner {
                    let from = pending.get_or_insert(Pending {
                        start: at,
                        roles: Roles::NONE,
                        elsewhere: false,
                    });
                    from.roles |= roles;
                    from.elsewhere |= attribute::is_path(&body);
                } else if roles.has(Roles::TEST) {
                    match around.last() {
                        Some(&start) => {
                            let open = start
                                + self.code[start..].iter().position(|&b| b == b'{').unwrap_or(0);
                            let end = self.matching(open).unwrap_or(self.code.len() - 1);
                            found.regions.push(self.region(start, end, Roles::TEST));
                        }
                        None => found.whole |= Roles::TEST,
                    }
                }
                at = end + 1;
                continue;
            }
            if let Some(attributes) = pending.take() {
                item = attributes.start;
                if !attributes.roles.is_empty()
                    && let Some(end) = self.item_end(at)
                {
                    found.regions.push(self.region(attributes.start, end, attributes.roles));
                    if around.is_empty()
                        && attributes.roles.has(Roles::TEST)
                        && !attributes.elsewhere
                    {
                        self.module(at, end, path, found);
                    }
                }
            }
            match byte {
                b'{' => {
                    around.push(item);
                    item = at + 1;
                }
                b'}' => {
                    around.pop();
                    item = at + 1;
                }
                b';' => item = at + 1,
                _ => {
                    item = if self.code[item..at].trim_ascii().is_empty() { at } else { item };
                    at += self.word(at).len().max(1);
                    continue;
                }
            }
            at += 1;
        }
    }

    /// The last byte of the item at `at`, or `None` if a field, statement or arm sits there.
    fn item_end(&self, at: usize) -> Option<usize> {
        let mut next = at;
        let mut ends_at_semicolon = false;
        loop {
            let word = self.word(next);
            let after = self.skip_space(next + word.len());
            match word {
                "pub" => {
                    let scoped = self.code.get(after) == Some(&b'(');
                    let end = if scoped { self.matching(after)? + 1 } else { after };
                    next = self.skip_space(end);
                    continue;
                }
                "unsafe" | "async" | "extern" | "default" | "auto" | "const" => {
                    ends_at_semicolon = word == "const";
                    let quoted = self.code.get(after) == Some(&b'"');
                    let end = if quoted {
                        after + 2 + memchr::memchr(b'"', &self.code[after + 1..])?
                    } else {
                        after
                    };
                    next = self.skip_space(end);
                    if self.code.get(next) == Some(&b'{') {
                        break;
                    }
                    if !matches!(
                        self.word(next),
                        "fn" | "unsafe" | "async" | "extern" | "impl" | "trait" | "mod" | "crate"
                    ) {
                        if word != "const" {
                            return None;
                        }
                        break;
                    }
                    if self.word(next) == "crate" {
                        ends_at_semicolon = true;
                        break;
                    }
                    ends_at_semicolon = false;
                    continue;
                }
                "static" | "type" | "use" => ends_at_semicolon = true,
                "fn" | "mod" | "struct" | "enum" | "union" | "impl" | "trait" | "macro_rules" => {}
                "" => return None,
                _ => {
                    let path =
                        |byte: &&u8| byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b':');
                    let end = next + self.code[next..].iter().take_while(path).count();
                    if self.code.get(end) != Some(&b'!') {
                        return None;
                    }
                }
            }
            break;
        }
        while next < self.code.len() {
            match self.code[next] {
                b';' => return Some(next),
                b'{' if !ends_at_semicolon => return self.matching(next),
                b'(' | b'[' | b'{' => next = self.matching(next)?,
                b')' | b']' | b'}' => return None,
                _ => {}
            }
            next += 1;
        }
        None
    }

    /// Records where `mod name;` keeps its source.
    fn module(&self, at: usize, end: usize, path: &Path, found: &mut Found) {
        let declaration = String::from_utf8_lossy(&self.code[at..end]);
        let mut words = declaration.split_whitespace().skip_while(|word| *word != "mod");
        let (Some(_), Some(name), None, b';') =
            (words.next(), words.next(), words.next(), self.code[end])
        else {
            return;
        };
        let name = name.strip_prefix("r#").unwrap_or(name);
        let mut directory = path.parent().unwrap_or(Path::new("")).to_path_buf();
        if let Some(stem) =
            path.file_stem().filter(|stem| !["mod", "lib", "main"].iter().any(|m| stem == m))
        {
            directory.push(stem);
        }
        found.test_modules.push(directory.join(format!("{name}.rs")));
        found.test_modules.push(directory.join(name));
    }

    fn blocks(&self, keyword: &str, found: &mut Found) {
        let mut at = 0;
        while let Some(next) = memmem::find(&self.code[at..], keyword.as_bytes()) {
            let start = at + next;
            at = start + keyword.len();
            let line = self.starts[self.line(start) - 1];
            if self.word(start) != keyword || !self.code[line..start].trim_ascii().is_empty() {
                continue;
            }
            let mut open = self.skip_space(at);
            if self.code.get(open) == Some(&b'"') {
                open += 2 + memchr::memchr(b'"', &self.code[open + 1..]).unwrap_or(0);
            }
            open = self.skip_space(open.min(self.code.len()));
            open = self.skip_space(open + self.word(open).len());
            if self.code.get(open) == Some(&b'{')
                && let Some(end) = self.matching(open)
            {
                found.regions.push(self.region(start, end, Roles::TEST));
                at = end;
            }
        }
    }
}
