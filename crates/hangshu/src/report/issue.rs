use crate::Language;

/// Something in a file that could not be read with certainty.
///
/// hangshu reads tokens, not grammar. Source that does not compile but still splits into tokens,
/// such as Rust missing a `;`, is counted normally and raises no issue. A file with issues is
/// still counted in full: each variant says how.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
#[cfg_attr(feature = "serde", serde(tag = "kind", rename_all = "kebab-case"))]
#[non_exhaustive]
pub enum Issue {
    /// A string opened on `line` never closes. One that may not span lines is taken to end with
    /// its line; any other runs to the end of the file, as it would for the language itself.
    UnterminatedString {
        /// 1-based line of the opener.
        line: u32,
    },
    /// A comment opened on `line` never closes, and runs to the end of the file.
    UnterminatedComment {
        /// 1-based line of the opener.
        line: u32,
    },
    /// A block of another language opened on `line` never closes. An unclosed Markdown fence runs
    /// to the end of the file; any other opener is taken as text.
    UnterminatedEmbed {
        /// 1-based line of the opener.
        line: u32,
    },
    /// The file is not valid UTF-8 or UTF-16. Its lines are counted from the bytes as they are.
    InvalidEncoding,
    /// A notebook is not the JSON it should be, so its cells could not be told apart; every line of the
    /// file is counted. Only arises where [`Counter::cells_only`](crate::Counter::cells_only) is on.
    MalformedNotebook,
    /// Several languages use this file's extension, and its content does not settle which this is.
    /// It is counted as the first, the most common one.
    AmbiguousLanguage {
        /// Every language it could be.
        candidates: Vec<Language>,
    },
}

impl Issue {
    /// The line the issue starts on, unless it concerns the whole file.
    pub const fn line(&self) -> Option<u32> {
        match self {
            Self::UnterminatedString { line }
            | Self::UnterminatedComment { line }
            | Self::UnterminatedEmbed { line } => Some(*line),
            Self::InvalidEncoding | Self::MalformedNotebook | Self::AmbiguousLanguage { .. } => {
                None
            }
        }
    }
}

impl std::fmt::Display for Issue {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::UnterminatedString { .. } => f.write_str("unterminated string"),
            Self::UnterminatedComment { .. } => f.write_str("unterminated comment"),
            Self::UnterminatedEmbed { .. } => f.write_str("unterminated embedded block"),
            Self::InvalidEncoding => f.write_str("invalid encoding"),
            Self::MalformedNotebook => f.write_str("malformed notebook"),
            Self::AmbiguousLanguage { candidates } => {
                f.write_str("ambiguous language:")?;
                candidates.iter().try_for_each(|language| write!(f, " {language}"))
            }
        }
    }
}
