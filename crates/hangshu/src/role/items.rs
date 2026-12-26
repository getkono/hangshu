//! Finds the items that syntax marks as tests, in source whose strings and comments are blanked.

use std::path::{Component, Path, PathBuf};

use memchr::memmem;

use super::{Found, Outline, attribute};
use crate::{
    Facts, Roles,
    simd::{self, ByteSet},
};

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
    /// Every bracket that closes, in order, and where.
    pairs: Vec<(usize, usize)>,
    /// Every `#`, `;`, `{` and `}`: nothing else ends an item, or says something of one.
    marks: Vec<usize>,
}

/// Attributes seen since the last item.
#[derive(Default)]
struct Pending {
    start: usize,
    roles: Roles,
    /// The value of `#[path = "…"]`.
    path: Option<String>,
}

/// An open brace.
struct Scope {
    /// Where the item it belongs to started.
    start: usize,
    /// The name of the module it opens.
    module: Option<String>,
    test: bool,
}

impl<'a> Source<'a> {
    fn new(outline: &'a Outline, text: &'a [u8]) -> Self {
        let newlines = memchr::memchr_iter(b'\n', text).map(|at| at + 1);
        let starts = std::iter::once(0).chain(newlines).collect();
        let code = &outline.code;
        let (mut pairs, mut marks, mut open) = (Vec::new(), Vec::new(), Vec::new());
        simd::each_event(code, &ByteSet::new(*b"#;(){}[]"), |at| {
            let byte = code[at];
            match byte {
                b'(' | b'[' | b'{' => {
                    open.push(pairs.len());
                    pairs.push((at, usize::MAX));
                }
                b')' | b']' | b'}' => {
                    if let Some(open) = open.pop() {
                        pairs[open].1 = at;
                    }
                }
                _ => {}
            }
            if matches!(byte, b'#' | b';' | b'{' | b'}') {
                marks.push(at);
            }
        });
        Self { code, text, facts: &outline.lines, starts, pairs, marks }
    }

    fn line(&self, at: usize) -> usize {
        self.starts.partition_point(|&start| start <= at)
    }

    /// Gives `roles` to the lines from `start` to `end`, and to the comments directly above them.
    fn mark(&self, start: usize, end: usize, roles: Roles, found: &mut Found) {
        let mut first = self.line(start);
        let mut above = first;
        while above > 1 {
            above -= 1;
            let facts = self.facts[above - 1];
            let line = self.text[self.starts[above - 1]..].trim_ascii_start();
            let about_parent = line.starts_with(b"//!") || line.starts_with(b"/*!");
            // Documentation belongs to the item even with blank lines between.
            if facts.has(Facts::COMMENT)
                && !facts.has(Facts::CODE)
                && !about_parent
                && (first == above + 1 || facts.has(Facts::DOC))
            {
                first = above;
            } else if !facts.has(Facts::BLANK) {
                break;
            }
        }
        found.lines.resize(self.starts.len(), Roles::NONE);
        for line in &mut found.lines[first - 1..self.line(end)] {
            *line |= roles;
        }
    }

    fn skip_space(&self, at: usize) -> usize {
        at + self.code[at..].iter().take_while(|byte| byte.is_ascii_whitespace()).count()
    }

    fn word(&self, at: usize) -> &'a str {
        let length = self.code[at..].iter().take_while(|&&byte| in_word(byte)).count();
        std::str::from_utf8(&self.code[at..at + length]).unwrap_or("")
    }

    /// The bracket that closes the one at `open`.
    fn matching(&self, open: usize) -> Option<usize> {
        let found = self.pairs.binary_search_by_key(&open, |pair| pair.0).ok()?;
        Some(self.pairs[found].1).filter(|&close| close != usize::MAX)
    }

    fn rust(&self, path: &Path, found: &mut Found) {
        let mut at = 0;
        let mut marks = self.marks.iter().copied().peekable();
        let mut pending: Option<Pending> = None;
        let mut around: Vec<Scope> = Vec::new();
        // Where the current item starts, with its attributes and without, and what those say.
        let (mut item, mut head) = (0, 0);
        let mut said = Pending::default();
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
                    let from =
                        pending.get_or_insert_with(|| Pending { start: at, ..Pending::default() });
                    from.roles |= roles;
                    if attribute::is_path(&body) {
                        let body = String::from_utf8_lossy(&self.text[bracket + 1..end]);
                        from.path = body.split('"').nth(1).map(str::to_owned);
                    }
                } else if roles.has(Roles::TEST) {
                    match around.last_mut() {
                        Some(scope) => {
                            scope.test = true;
                            let start = scope.start;
                            let open = start
                                + self.code[start..].iter().position(|&b| b == b'{').unwrap_or(0);
                            let end = self.matching(open).unwrap_or(self.code.len() - 1);
                            self.mark(start, end, Roles::TEST, found);
                        }
                        None => found.whole |= Roles::TEST,
                    }
                }
                at = end + 1;
                continue;
            }
            if let Some(attributes) = pending.take() {
                (item, head) = (attributes.start, at);
                if !attributes.roles.is_empty()
                    && let Some(end) = self.item_end(at)
                {
                    self.mark(item, end, attributes.roles, found);
                }
                said = attributes;
            }
            let is_test = || {
                found.whole.has(Roles::TEST)
                    || said.roles.has(Roles::TEST)
                    || around.last().is_some_and(|scope| scope.test)
            };
            match byte {
                b'{' => {
                    let module = module_name(&self.code[head..at]);
                    let test = is_test();
                    around.push(Scope { start: item, module, test });
                }
                b'}' => {
                    around.pop();
                }
                b';' => {
                    if is_test()
                        && let Some(name) = module_name(&self.code[head..at])
                    {
                        let inside = around.iter().filter_map(|scope| scope.module.as_deref());
                        let at = module_files(path, inside, &name, said.path.as_deref());
                        found.test_modules.extend(at);
                    }
                }
                _ => {
                    if self.code[item..at].trim_ascii().is_empty() {
                        (item, head) = (at, at);
                    }
                    // A `#` in a word, as in `r#type`, is part of it.
                    let in_word =
                        |mark: usize| self.code[mark] == b'#' && in_word(self.code[mark - 1]);
                    while marks.next_if(|&mark| mark <= at || in_word(mark)).is_some() {}
                    at = marks.peek().copied().unwrap_or(self.code.len());
                    continue;
                }
            }
            at += 1;
            (item, head) = (at, at);
            said = Pending::default();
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
                b'{' if !ends_at_semicolon
                    && !self.code[..next].trim_ascii_end().ends_with(b"<") =>
                {
                    return self.matching(next);
                }
                b'(' | b'[' | b'{' => next = self.matching(next)?,
                b')' | b']' | b'}' => return None,
                _ => {}
            }
            next += 1;
        }
        None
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
                self.mark(start, end, Roles::TEST, found);
                at = end;
            }
        }
    }
}

fn in_word(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'#')
}

/// The name in `mod name` or `pub(…) mod name`.
fn module_name(declaration: &[u8]) -> Option<String> {
    let declaration = String::from_utf8_lossy(declaration);
    let mut words = declaration.rsplit(|c: char| c.is_whitespace() || c == ')');
    let name = words.by_ref().find(|word| !word.is_empty())?;
    let keyword = words.find(|word| !word.is_empty())?;
    (keyword == "mod").then(|| name.strip_prefix("r#").unwrap_or(name).to_owned())
}

/// Where `mod name;` in the file at `path`, within the modules `inside`, keeps its source.
fn module_files<'n>(
    path: &Path,
    inside: impl Iterator<Item = &'n str>,
    name: &str,
    elsewhere: Option<&str>,
) -> Vec<PathBuf> {
    let beside = path.parent().unwrap_or(Path::new(""));
    let mut inside = inside.peekable();
    let is_nested = inside.peek().is_some();
    let stem = path.file_stem().filter(|_| !owns_directory(path));
    let below =
        beside.join(stem.map_or(Path::new(""), Path::new)).join(inside.collect::<PathBuf>());
    match elsewhere {
        Some(elsewhere) => {
            let file = normal(&if is_nested { below } else { beside.into() }.join(elsewhere));
            let is_mod = file.file_name().is_some_and(|name| name == "mod.rs");
            // Its own modules are beside it, unless that is where this file is too.
            let modules = file.parent().filter(|modules| is_mod && *modules != beside);
            let modules = modules.map(Path::to_owned);
            std::iter::once(file).chain(modules).collect()
        }
        None => vec![below.join(format!("{name}.rs")), below.join(name)],
    }
}

/// Whether the modules a file declares are beside it, not in a directory of its name.
fn owns_directory(path: &Path) -> bool {
    let named = ["mod.rs", "lib.rs", "main.rs", "build.rs"];
    let beside = path.parent().unwrap_or(Path::new(""));
    let is_target = ["tests", "examples", "benches"].iter().any(|name| beside.ends_with(name))
        && beside.iter().all(|part| part != "src");
    named.iter().any(|name| path.file_name() == Some(name.as_ref()))
        || is_target
        || beside.ends_with("src/bin")
}

/// `path` without `.` and `..`, as far as its text allows.
fn normal(path: &Path) -> PathBuf {
    let mut normal = PathBuf::new();
    for part in path.components() {
        match part {
            Component::CurDir => {}
            Component::ParentDir
                if matches!(normal.components().next_back(), Some(Component::Normal(_))) =>
            {
                normal.pop();
            }
            part => normal.push(part),
        }
    }
    normal
}
