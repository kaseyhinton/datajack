//! Finding, reading and summing up books.

mod epub;
mod file;
mod library;
mod pdf;

pub use file::{BookFile, FileProblem, FileReader};
pub use library::{Library, LibraryProblem, Match};
pub use pdf::{HELPER_FLAG, helper};
