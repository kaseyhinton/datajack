//! Reads a book file the learner adds. Files are only ever opened for reading.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use super::library::without_notices;
use super::{epub, pdf};
use crate::claude::Cancel;

/// The endings of the files that work.
pub const ENDINGS: [&str; 3] = ["epub", "pdf", "txt"];

/// The text of a book file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BookFile {
    /// From inside the file if it says, or else from its name.
    pub title: String,
    pub author: Option<String>,
    pub text: String,
}

/// Why a file cannot be read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FileProblem {
    NotFound,
    /// It is a folder, or not one of the types that work.
    WrongType,
    /// Another program is using it, or this account may not read it.
    NotAllowed,
    /// It has a password or copy protection.
    Locked,
    Damaged,
    Empty,
    /// A PDF that holds only pictures of pages.
    Pictures,
    TooBig,
    Stopped,
}

impl FileProblem {
    pub fn message(self) -> &'static str {
        match self {
            FileProblem::NotFound => {
                "There is no file with that name. Check the spelling, or pick it from the list."
            }
            FileProblem::WrongType => {
                "That is not a file type that works. Use an e-book (EPUB), a PDF or a plain text file."
            }
            FileProblem::NotAllowed => {
                "The file could not be opened. Another program may be using it, or your account may not be allowed to read it."
            }
            FileProblem::Locked => {
                "The file is locked with a password or copy protection, so its text cannot be read."
            }
            FileProblem::Damaged => "The file is damaged, or is not really the type its name says.",
            FileProblem::Empty => "The file has no text in it.",
            FileProblem::Pictures => {
                "This PDF is made only of scanned pictures of pages. There is no text in it to read."
            }
            FileProblem::TooBig => "The file is too big. Files up to 300 MB work.",
            FileProblem::Stopped => "Stopped.",
        }
    }
}

const MAX_BYTES: u64 = 300 * 1024 * 1024;

/// What a reader finds inside a file.
#[derive(Debug, Default)]
pub struct Inside {
    pub title: Option<String>,
    pub author: Option<String>,
    pub text: String,
}

#[derive(Debug, Clone)]
pub struct FileReader {
    /// The DataJack program, which reads PDFs in a process of their own.
    program: PathBuf,
}

impl FileReader {
    pub fn new() -> io::Result<Self> {
        Ok(FileReader {
            program: std::env::current_exe()?,
        })
    }

    pub fn with_program(program: impl Into<PathBuf>) -> Self {
        FileReader {
            program: program.into(),
        }
    }

    pub fn read(&self, path: &Path, cancel: &Cancel) -> Result<BookFile, FileProblem> {
        let about = fs::metadata(path).map_err(why)?;
        let ending = path
            .extension()
            .map(|e| e.to_string_lossy().to_ascii_lowercase())
            .unwrap_or_default();
        if about.is_dir() || !ENDINGS.contains(&ending.as_str()) {
            return Err(FileProblem::WrongType);
        }
        if about.len() == 0 {
            return Err(FileProblem::Empty);
        }
        if about.len() > MAX_BYTES {
            return Err(FileProblem::TooBig);
        }
        let bytes = fs::read(path).map_err(why)?;
        let inside = match ending.as_str() {
            "epub" => epub::read(&bytes)?,
            "pdf" => pdf::read(&self.program, path, &bytes, cancel)?,
            _ => Inside {
                text: decode(&bytes)?,
                ..Inside::default()
            },
        };
        let text = without_notices(&inside.text);
        if !text.chars().any(char::is_alphanumeric) {
            return Err(FileProblem::Empty);
        }
        let from_name = || {
            let stem = path.file_stem().unwrap_or_default().to_string_lossy();
            stem.replace('_', " ").trim().to_string()
        };
        let known = |t: Option<String>| {
            t.map(|t| t.split_whitespace().collect::<Vec<_>>().join(" "))
                .filter(|t| !t.is_empty())
        };
        Ok(BookFile {
            title: known(inside.title).unwrap_or_else(from_name),
            author: known(inside.author),
            text: text.to_string(),
        })
    }
}

fn why(error: io::Error) -> FileProblem {
    match error.kind() {
        io::ErrorKind::NotFound | io::ErrorKind::NotADirectory | io::ErrorKind::InvalidFilename => {
            FileProblem::NotFound
        }
        _ => FileProblem::NotAllowed,
    }
}

/// Works out how a plain text file spells its letters.
fn decode(bytes: &[u8]) -> Result<String, FileProblem> {
    if let Some((encoding, _)) = encoding_rs::Encoding::for_bom(bytes) {
        return Ok(encoding.decode(bytes).0.into_owned());
    }
    // Text never holds zero bytes, so this is some other kind of file with the wrong name.
    if bytes.contains(&0) {
        return Err(FileProblem::Damaged);
    }
    Ok(match std::str::from_utf8(bytes) {
        Ok(text) => text.to_string(),
        // Older Windows files.
        Err(_) => encoding_rs::WINDOWS_1252.decode(bytes).0.into_owned(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_usual_ways_of_spelling_letters() {
        assert_eq!(decode("naïve".as_bytes()).unwrap(), "naïve");
        assert_eq!(decode(b"\xEF\xBB\xBFhi").unwrap(), "hi");
        assert_eq!(decode(b"na\xEFve \x93x\x94").unwrap(), "naïve “x”");
        assert_eq!(decode(b"\xFF\xFEh\0i\0").unwrap(), "hi");
        assert_eq!(decode(b"MZ\0\0\x01"), Err(FileProblem::Damaged));
    }
}
