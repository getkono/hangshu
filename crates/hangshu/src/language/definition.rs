use super::Token;

/// How well a language's definition is tested.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize), serde(rename_all = "lowercase"))]
#[non_exhaustive]
pub enum Confidence {
    /// Checked only by sources generated from its own definition.
    Basic,
    /// Checked by tests written for the language.
    Verified,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Mode {
    Code,
    /// Text is comments; fenced blocks are code in the language they name.
    Prose,
    /// Text, with nothing else in it.
    Text,
    Notebook,
}

/// What a language is called, which files are written in it, and its lexical syntax.
///
/// ```
/// use hangshu::{Definition, Token};
/// const FOO: Definition = Definition::new("Foo").extensions(&["foo"]).syntax(&[Token::line("%")]);
/// ```
#[derive(Clone, Debug)]
pub struct Definition {
    pub(crate) name: &'static str,
    pub(crate) extensions: &'static [&'static str],
    pub(crate) filenames: &'static [&'static str],
    pub(crate) interpreters: &'static [&'static str],
    pub(crate) aliases: &'static [&'static str],
    pub(crate) syntax: &'static [Token],
    pub(crate) mode: Mode,
    pub(crate) outside: Option<(&'static str, &'static str)>,
    pub(crate) confidence: Confidence,
    pub(crate) note: Option<&'static str>,
}

impl Definition {
    /// A language with no files and no comments.
    pub const fn new(name: &'static str) -> Self {
        Self {
            name,
            extensions: &[],
            filenames: &[],
            interpreters: &[],
            aliases: &[],
            syntax: &[],
            mode: Mode::Code,
            outside: None,
            confidence: Confidence::Basic,
            note: None,
        }
    }

    /// File extensions, without the leading dot. `blade.php` is one extension.
    ///
    /// A lower-case one matches in any case. One with capitals matches only as written, comes before
    /// the lower-case one, and is ignored where the whole file name is in capitals: `a.C`, not `A.C`.
    #[must_use]
    pub const fn extensions(mut self, extensions: &'static [&'static str]) -> Self {
        self.extensions = extensions;
        self
    }

    /// Whole file names, lower-case.
    #[must_use]
    pub const fn filenames(mut self, filenames: &'static [&'static str]) -> Self {
        self.filenames = filenames;
        self
    }

    /// Programs a `#!` line may name, without version numbers.
    #[must_use]
    pub const fn interpreters(mut self, interpreters: &'static [&'static str]) -> Self {
        self.interpreters = interpreters;
        self
    }

    /// Other lower-case names, as Markdown fences and `lang` attributes write them.
    #[must_use]
    pub const fn aliases(mut self, aliases: &'static [&'static str]) -> Self {
        self.aliases = aliases;
        self
    }

    /// The language's comments and strings. Where two openers match, the longer one wins, then the
    /// earlier one.
    #[must_use]
    pub const fn syntax(mut self, syntax: &'static [Token]) -> Self {
        self.syntax = syntax;
        self
    }

    /// What to know about how it is counted, such as what is misread.
    #[must_use]
    pub const fn note(mut self, note: &'static str) -> Self {
        self.note = Some(note);
        self
    }

    pub(crate) const fn text(mut self) -> Self {
        self.mode = Mode::Text;
        self
    }

    pub(crate) const fn prose(mut self) -> Self {
        self.mode = Mode::Prose;
        self
    }

    pub(crate) const fn notebook(mut self) -> Self {
        self.mode = Mode::Notebook;
        self
    }

    /// The file starts in `language`, up to the first `open`.
    pub(crate) const fn outside(mut self, language: &'static str, open: &'static str) -> Self {
        self.outside = Some((language, open));
        self
    }

    pub(crate) const fn verified(mut self) -> Self {
        self.confidence = Confidence::Verified;
        self
    }
}
