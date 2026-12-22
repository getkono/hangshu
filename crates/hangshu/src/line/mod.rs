//! What a line holds, and how that folds into code, comment or blank.

mod counts;
mod facts;
mod rule;

pub use counts::Counts;
pub use facts::{Facts, Roles};
pub use rule::{Kind, Rule};

/// One physical line.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct Line {
    /// 1-based line number.
    pub number: u32,
    /// The line's kind under the counter's [`Rule`].
    pub kind: Kind,
    /// The language the line is written in; an embedded one inside its block.
    pub language: crate::Language,
    /// What was seen on the line, before any rule.
    pub facts: Facts,
    /// Whether the line is test, benchmark or example code.
    pub roles: Roles,
}

#[cfg(test)]
mod tests;
