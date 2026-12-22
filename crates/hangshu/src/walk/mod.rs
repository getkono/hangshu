//! Counting many files at once.

mod options;
mod parallel;

pub use options::{InvalidPattern, Walk};
pub use parallel::TreeReport;
