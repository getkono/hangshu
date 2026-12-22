use super::Facts;

/// The three things a line can count as.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize), serde(rename_all = "lowercase"))]
pub enum Kind {
    /// Holds code, or part of a string that is not documentation.
    Code,
    /// Holds only comments or documentation.
    Comment,
    /// Holds nothing.
    Blank,
}

/// How [`Facts`] fold into a [`Kind`].
///
/// By default a line is blank when it holds only whitespace, wherever it sits; code when anything
/// on it is outside comments and documentation; and a comment otherwise.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rule {
    region: bool,
    bare_blank: bool,
    docstrings: Kind,
}

impl Rule {
    /// Whitespace-only lines are always blank, and docstrings are comments.
    pub const DEFAULT: Self = Self { region: false, bare_blank: false, docstrings: Kind::Comment };

    /// How tokei counts: a blank line inside a comment is a comment, one inside a string is code,
    /// and docstrings are code.
    pub const REGION: Self = Self { region: true, bare_blank: false, docstrings: Kind::Code };

    /// Count docstrings as `kind`.
    #[must_use]
    pub const fn docstrings(mut self, kind: Kind) -> Self {
        self.docstrings = kind;
        self
    }

    /// Whether a lone comment marker (`//`, ` * `) is blank.
    #[must_use]
    pub const fn bare_markers_blank(mut self, blank: bool) -> Self {
        self.bare_blank = blank;
        self
    }

    /// The kind of a line holding `facts`.
    pub const fn kind(self, facts: Facts) -> Kind {
        let inside = facts.has(Facts::COMMENT) || facts.has(Facts::STRING);
        if facts.has(Facts::BLANK) && !(self.region && inside) {
            return Kind::Blank;
        }
        if facts.has(Facts::CODE) {
            return Kind::Code;
        }
        if facts.has(Facts::STRING) {
            return if facts.has(Facts::DOC) { self.docstrings } else { Kind::Code };
        }
        if facts.has(Facts::BARE) && self.bare_blank { Kind::Blank } else { Kind::Comment }
    }
}

impl Default for Rule {
    fn default() -> Self {
        Self::DEFAULT
    }
}
