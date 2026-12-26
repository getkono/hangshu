//! Languages: their definitions, and which file is written in which.

mod definition;
mod detect;
mod grammar;
mod registry;
mod table;
mod token;

use std::sync::OnceLock;

pub(crate) use definition::Mode;
pub use definition::{Confidence, Definition};
pub use detect::Detection;
pub(crate) use grammar::{Grammar, Quick};
pub use registry::Registry;
pub use token::{At, Heredoc, Token};
pub(crate) use token::{Escape, Hole, Shape};

#[derive(Debug)]
struct Entry {
    definition: Definition,
    grammar: OnceLock<Grammar>,
}

/// A language. Copying, comparing and hashing one is free.
#[derive(Clone, Copy)]
pub struct Language(&'static Entry);

impl Language {
    /// The built-in language of this name or alias, in any case.
    ///
    /// ```
    /// assert_eq!(hangshu::Language::named("rs").unwrap().name(), "Rust");
    /// ```
    pub fn named(name: &str) -> Option<Self> {
        Registry::builtin().named(name)
    }

    /// The language's name.
    pub fn name(self) -> &'static str {
        self.0.definition.name
    }

    /// The file extensions it claims, without the leading dot.
    pub fn extensions(self) -> &'static [&'static str] {
        self.0.definition.extensions
    }

    /// The whole file names it claims, lower-case.
    pub fn filenames(self) -> &'static [&'static str] {
        self.0.definition.filenames
    }

    /// How well its definition is tested.
    pub fn confidence(self) -> Confidence {
        self.0.definition.confidence
    }

    /// What to know about how it is counted, if anything.
    pub fn note(self) -> Option<&'static str> {
        self.0.definition.note
    }

    pub(crate) fn definition(self) -> &'static Definition {
        &self.0.definition
    }

    pub(crate) fn grammar(self) -> &'static Grammar {
        self.0.grammar.get_or_init(|| Grammar::new(&self.0.definition))
    }

    /// Definitions live as long as the process, which is what makes the handle free to copy.
    fn intern(definition: Definition) -> Self {
        Self(Box::leak(Box::new(Entry { definition, grammar: OnceLock::new() })))
    }
}

impl PartialEq for Language {
    fn eq(&self, other: &Self) -> bool {
        std::ptr::eq(self.0, other.0)
    }
}

impl Eq for Language {}

impl std::hash::Hash for Language {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        std::ptr::hash(self.0, state);
    }
}

impl Ord for Language {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        let address = |language: &Self| std::ptr::from_ref(language.0).addr();
        self.name().cmp(other.name()).then_with(|| address(self).cmp(&address(other)))
    }
}

impl PartialOrd for Language {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

impl std::fmt::Debug for Language {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Language({})", self.name())
    }
}

impl std::fmt::Display for Language {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.pad(self.name())
    }
}

#[cfg(feature = "serde")]
impl serde::Serialize for Language {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(self.name())
    }
}
