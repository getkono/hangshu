//! Counts lines of code, comments and blanks, one line at a time, in several hundred languages.
//!
//! [`Counter`] is where to start: it counts bytes, files, or with [`Walk`] whole trees. Every line
//! is first described by [`Facts`], then folded into a [`Kind`] by a [`Rule`], so code, comments
//! and blanks always add up to the number of physical lines. What cannot be read with certainty is
//! reported as an [`Issue`], which also says how malformed files are counted.

mod counter;
mod decode;
mod language;
mod line;
mod report;
mod role;
mod scan;
mod simd;
#[cfg(feature = "walk")]
mod walk;

pub use counter::Counter;
pub use decode::Encoding;
pub use language::{At, Confidence, Definition, Detection, Heredoc, Language, Registry, Token};
pub use line::{Counts, Facts, Kind, Line, Roles, Rule};
pub use report::{FileReport, Issue, Skip, Tally};
pub use role::Generated;
#[cfg(feature = "walk")]
pub use walk::{InvalidPattern, TreeReport, Walk};

#[cfg(all(doctest, feature = "walk"))]
#[doc = include_str!("../../../README.md")]
struct Readme;
