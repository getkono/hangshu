use std::path::Path;

use crate::{
    Counter, Facts, Language,
    language::{Mode, Shape},
};

/// Why a file was taken for generated.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize), serde(rename_all = "kebab-case"))]
#[non_exhaustive]
pub enum Generated {
    /// A comment at its top says so.
    Header,
    /// It is a package manager's lock file.
    Lockfile,
    /// Only a tool writes files of this name, such as `gradlew` or `*.pb.go`.
    Name,
    /// JavaScript or CSS squeezed into long lines, or compiled with a source map.
    Minified,
    /// `.gitattributes` marks it `linguist-generated`.
    Attribute,
}

/// How many leading lines may say so. Go allows any line before `package`.
const HEADER_LINES: usize = 10;

const LOCKFILES: &[&str] = &[
    "package-lock.json",
    "npm-shrinkwrap.json",
    "pnpm-lock.yaml",
    "yarn.lock",
    "bun.lock",
    "deno.lock",
    "Cargo.lock",
    "Gemfile.lock",
    "poetry.lock",
    "uv.lock",
    "Pipfile.lock",
    "composer.lock",
    "flake.lock",
    "go.sum",
    "packages.lock.json",
    "PklProject.deps.json",
    "pdm.lock",
    "pixi.lock",
    "mise.lock",
    "MODULE.bazel.lock",
    "Package.resolved",
    ".terraform.lock.hcl",
];

const NAMES: &[&str] = &["gradlew", "gradlew.bat", "mvnw", "mvnw.cmd", "Cargo.toml.orig"];
const SUFFIXES: &[&str] = &[
    ".pb.go",
    ".pb.cc",
    ".pb.h",
    ".pb.swift",
    "_pb2.py",
    "_pb2_grpc.py",
    ".pb.dart",
    ".pbenum.dart",
    ".pbjson.dart",
    ".pbserver.dart",
    ".freezed.dart",
    ".g.dart",
    ".g.cs",
    ".g.i.cs",
    ".designer.cs",
    ".designer.vb",
    ".zep.c",
    ".zep.h",
    ".zep.php",
    ".generated.mbti",
];

/// The average line of a minified file is longer than this, as Linguist has it.
const MINIFIED: usize = 110;

pub(super) fn by_text(language: Language, path: &Path, text: &[u8]) -> Option<Generated> {
    if path.file_name().is_some_and(|name| LOCKFILES.iter().any(|lock| name == *lock)) {
        return Some(Generated::Lockfile);
    }
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    let lower = name.to_ascii_lowercase();
    if NAMES.contains(&&*name) || SUFFIXES.iter().any(|suffix| lower.ends_with(suffix)) {
        return Some(Generated::Name);
    }
    if matches!(language.name(), "JavaScript" | "CSS") && is_minified(text) {
        return Some(Generated::Minified);
    }
    has_header(language, text).then_some(Generated::Header)
}

fn is_minified(text: &[u8]) -> bool {
    let lines = memchr::memchr_iter(b'\n', text).count() + 1;
    let tail = &text[text.len().saturating_sub(4096)..];
    let mapped = memchr::memmem::rfind(tail, b"# sourceMappingURL=").is_some_and(|at| {
        let line = memchr::memrchr(b'\n', &tail[..at]).map_or(0, |line| line + 1);
        matches!(&tail[line..at], b"//" | b"/*")
    });
    mapped || text.len() / lines > MINIFIED
}

/// One of these is in every header [`says_so`] knows.
const HINTS: [&[u8]; 4] = [b"generat", b"do not edit", b"automatically created", b"image dump"];

fn has_header(language: Language, text: &[u8]) -> bool {
    let definition = language.definition();
    if definition.mode != Mode::Code {
        return false;
    }
    let end = if definition.name == "Go" {
        memchr::memmem::find(text, b"\npackage ").unwrap_or(0)
    } else {
        let lines = if definition.name == "HTML" { 4 * HEADER_LINES } else { HEADER_LINES };
        memchr::memchr_iter(b'\n', text).nth(lines - 1).unwrap_or(text.len())
    };
    let head = text[..end].to_ascii_lowercase();
    if !HINTS.iter().any(|hint| memchr::memmem::find(&head, hint).is_some()) {
        return false;
    }
    if definition.name == "HTML" && names_a_generator(&String::from_utf8_lossy(&head)) {
        return true;
    }
    let comments = |shape| matches!(shape, Shape::Line | Shape::Block { .. });
    let commentless = !definition.syntax.iter().any(|token| comments(token.shape));
    let mut lines = head.split(|&byte| byte == b'\n').map(String::from_utf8_lossy);
    let mut marked = false;
    Counter::new().roles(false).scan(language, &text[..end], |line| {
        let documents = line.facts.has(Facts::COMMENT) || line.facts.has(Facts::DOC);
        let text = lines.next().unwrap_or_default();
        marked |= (commentless || documents && !line.facts.has(Facts::CODE)) && says_so(&text);
    });
    marked
}

/// Not every `<meta name="generator">`: themes that people write name their site builder.
fn names_a_generator(head: &str) -> bool {
    head.split("<meta").skip(1).filter_map(|tag| tag.split('>').next()).any(|tag| {
        tag.contains("generator")
            && ["org mode", "latex2html", "groff", "makeinfo", "texi2html", "ronn"]
                .iter()
                .any(|tool| tag.contains(tool))
    })
}

fn says_so(line: &str) -> bool {
    let words = line.trim_start_matches(|c: char| !c.is_alphanumeric());
    if words.starts_with("generated by ") || words.starts_with("generated from ") {
        return true;
    }
    [
        "@generated",
        "do not edit",
        "auto-generated",
        "autogenerated",
        "auto generated",
        "automatically generated",
        "file is generated",
        "file was generated",
        "file has been generated",
        "code generated by",
        "code was generated by",
        "is a generated file",
        "automatically created by",
        "source image dump",
    ]
    .iter()
    .any(|marker| line.contains(marker))
}

/// The `linguist-generated` lines of a tree's `.gitattributes`.
#[cfg(feature = "walk")]
#[derive(Debug, Default)]
pub(crate) struct Attributes(Vec<(std::path::PathBuf, ignore::gitignore::Gitignore, Option<bool>)>);

#[cfg(feature = "walk")]
impl Attributes {
    /// Adds the `.gitattributes` in `directory`.
    pub(crate) fn add(&mut self, directory: &Path, text: &str) {
        for line in text.lines() {
            let mut fields = line.split_whitespace();
            let Some(pattern) = fields.next().filter(|p| !p.starts_with(['#', '!'])) else {
                continue;
            };
            let mut state = fields.filter_map(|field| match field {
                "linguist-generated" => Some(Some(true)),
                "-linguist-generated" => Some(Some(false)),
                "!linguist-generated" => Some(None),
                _ => Some(Some(field.strip_prefix("linguist-generated=")? != "false")),
            });
            let mut builder = ignore::gitignore::GitignoreBuilder::new(directory);
            if let Some(state) = state.next_back()
                && builder.add_line(None, pattern).is_ok()
                && let Ok(matcher) = builder.build()
            {
                self.0.push((directory.to_owned(), matcher, state));
            }
        }
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// Puts the deepest directory, and in it the last line, first.
    pub(crate) fn sort(&mut self) {
        self.0.reverse();
        self.0.sort_by_key(|(directory, ..)| std::cmp::Reverse(directory.components().count()));
    }

    /// `found`, unless a line for `path` says otherwise.
    pub(crate) fn apply(&self, path: &Path, found: Option<Generated>) -> Option<Generated> {
        let decides = self.0.iter().find(|(directory, matcher, _)| {
            path.starts_with(directory) && matcher.matched(path, false).is_ignore()
        });
        match decides {
            Some((.., Some(true))) => Some(Generated::Attribute),
            Some((.., Some(false))) => None,
            _ => found,
        }
    }
}
