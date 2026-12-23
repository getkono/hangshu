use super::{Facts, Kind, Rule};

/// Line totals. `code + comments + blanks` is always the number of physical lines.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
#[non_exhaustive]
pub struct Counts {
    /// Lines of code.
    pub code: u64,
    /// Lines of comments.
    pub comments: u64,
    /// Blank lines.
    pub blanks: u64,
    /// The part of `comments` that is documentation.
    pub docs: u64,
    /// The part of `docs` that is docstrings rather than doc comments.
    pub docstrings: u64,
    /// The part of `blanks` inside a comment or documentation.
    pub blanks_in_comments: u64,
    /// The part of `blanks` inside any other string.
    pub blanks_in_strings: u64,
}

impl Counts {
    /// Physical lines.
    pub const fn lines(&self) -> u64 {
        self.code + self.comments + self.blanks
    }

    pub(crate) fn add(&mut self, facts: Facts, lines: u64, rule: Rule) {
        match rule.kind(facts) {
            Kind::Code => self.code += lines,
            Kind::Comment => {
                self.comments += lines;
                if facts.has(Facts::DOC) {
                    self.docs += lines;
                    if facts.has(Facts::STRING) && !facts.has(Facts::COMMENT) {
                        self.docstrings += lines;
                    }
                }
            }
            Kind::Blank => {
                self.blanks += lines;
                if facts.has(Facts::STRING) && !facts.has(Facts::DOC) {
                    self.blanks_in_strings += lines;
                } else if facts.has(Facts::STRING) || facts.has(Facts::COMMENT) {
                    self.blanks_in_comments += lines;
                }
            }
        }
    }
}

impl std::ops::AddAssign for Counts {
    fn add_assign(&mut self, other: Self) {
        self.code += other.code;
        self.comments += other.comments;
        self.blanks += other.blanks;
        self.docs += other.docs;
        self.docstrings += other.docstrings;
        self.blanks_in_comments += other.blanks_in_comments;
        self.blanks_in_strings += other.blanks_in_strings;
    }
}

impl std::iter::Sum for Counts {
    fn sum<I: Iterator<Item = Self>>(counts: I) -> Self {
        counts.fold(Self::default(), |mut total, next| {
            total += next;
            total
        })
    }
}
