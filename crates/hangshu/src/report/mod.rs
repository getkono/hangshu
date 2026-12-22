//! What counting a file gives back.

mod file;
mod issue;
mod tally;

pub use file::{FileReport, Skip};
pub use issue::Issue;
pub(crate) use tally::Tally;
