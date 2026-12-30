//! Finding, reading and summing up books.

mod epub;
mod file;
mod library;
mod pdf;
mod summary;

pub use file::{BookFile, ENDINGS, FileProblem, FileReader};
pub use library::{Library, LibraryProblem, Match};
pub use pdf::{HELPER_FLAG, helper};
pub(crate) use summary::COPY_SITES;
pub use summary::{Idea, MadeFrom, PART, Summariser, Summary, Trouble, WebNotes, split};
