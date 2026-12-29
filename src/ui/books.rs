//! What happens on the two book screens.

use super::app::{Act, App, Done, Goal, Screen};
use super::input::TextInput;
use super::motion::Kind;
use super::picker::Picker;
use crate::books::{
    BookFile, FileProblem, FileReader, Library, LibraryProblem, MadeFrom, Match, Summariser,
    Summary, Trouble,
};
use crate::claude::{Claude, Problem, Progress, WebPage};

/// What the learner asked for, kept so it can be tried again.
#[derive(Clone)]
enum Ask {
    Find { title: String, author: String },
    Take(Match),
    Web { title: String, author: String },
    Text(ReadyText),
}

/// The text of the learner's own file, ready to sum up.
#[derive(Clone)]
pub struct ReadyText {
    title: String,
    author: Option<String>,
    text: String,
}

impl From<BookFile> for ReadyText {
    fn from(f: BookFile) -> Self {
        ReadyText {
            title: f.title,
            author: f.author,
            text: f.text,
        }
    }
}

/// What came of asking for a book.
pub enum Shelf {
    Matches(Vec<Match>),
    Summed(Box<Summary>, LibraryState),
    Trouble(Trouble),
}

/// How the look in Project Gutenberg went, when the web was used instead.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum LibraryState {
    Fine,
    Unreachable,
}

pub struct Books {
    pub title: TextInput,
    pub author: TextInput,
    /// Shown while the learner waits.
    pub asked: String,
    ask: Option<Ask>,
    pub matches: Vec<Match>,
    pub summary: Option<Summary>,
    pub library: LibraryState,
    pub trouble: Option<Trouble>,
    pub picker: Picker,
    pub file_problem: Option<FileProblem>,
    /// Where books come from. Tests use their own.
    pub shelves: Library,
    pub files: Option<FileReader>,
    summariser: Summariser,
}

impl Books {
    pub fn new(claude: Claude) -> Self {
        Books {
            title: TextInput::default(),
            author: TextInput::default(),
            asked: String::new(),
            ask: None,
            matches: Vec::new(),
            summary: None,
            library: LibraryState::Fine,
            trouble: None,
            picker: Picker::default(),
            file_problem: None,
            shelves: Library::default(),
            files: FileReader::new().ok(),
            summariser: Summariser::new(claude),
        }
    }

    /// The web pages the open summary was made from.
    pub fn pages(&self) -> &[WebPage] {
        match self.summary.as_ref().map(|s| &s.made_from) {
            Some(MadeFrom::Web(pages)) => pages,
            _ => &[],
        }
    }

    /// Whether adding a file is the best next step.
    pub fn needs_a_file(&self) -> bool {
        matches!(
            self.trouble,
            Some(Trouble::TooLittle | Trouble::NoWeb | Trouble::Library(_))
        )
    }
}

impl App {
    pub(super) fn book_actions(&self, acts: &mut Vec<Act>) {
        let b = &self.books;
        acts.extend([Act::BookTitle, Act::BookAuthor, Act::GetSummary]);
        if !b.needs_a_file() {
            acts.push(Act::OwnFile);
        }
        if self.waiting_on(Screen::Books).is_some() {
            acts.push(Act::Stop);
            return;
        }
        if b.needs_a_file() {
            acts.push(Act::OwnFile);
        }
        if b.trouble.is_some() {
            acts.push(Act::Retry);
        }
        acts.extend((0..b.matches.len()).map(Act::Book));
        let from_library = b
            .summary
            .as_ref()
            .is_some_and(|s| s.made_from == MadeFrom::Library);
        if !b.matches.is_empty() || from_library {
            acts.push(Act::LookOnWeb);
        }
        acts.extend((0..b.pages().len()).map(Act::Page));
    }

    pub(super) fn file_actions(&self, acts: &mut Vec<Act>) {
        acts.push(Act::FilePath);
        if self.waiting_on(Screen::AddFile).is_some() {
            acts.push(Act::Stop);
            return;
        }
        acts.extend([Act::SumUpFile, Act::Cancel]);
        acts.extend((0..self.books.picker.entries.len()).map(Act::Entry));
    }

    pub(super) fn run_book(&mut self, act: Act) {
        match act {
            Act::BookTitle | Act::BookAuthor | Act::GetSummary => {
                if self.books.title.is_blank() {
                    self.set_focus(Act::BookTitle);
                    return;
                }
                let title = self.books.title.text().trim().to_string();
                let author = self.books.author.text().trim().to_string();
                self.ask_for_book(Ask::Find { title, author });
            }
            Act::Book(i) => {
                if let Some(book) = self.books.matches.get(i).cloned() {
                    self.ask_for_book(Ask::Take(book));
                }
            }
            Act::LookOnWeb => {
                let title = self.books.title.text().trim().to_string();
                let author = self.books.author.text().trim().to_string();
                self.ask_for_book(Ask::Web { title, author });
            }
            Act::OwnFile => {
                self.books.file_problem = None;
                self.books.picker.open_first();
                self.books.picker.refresh();
                self.go(Screen::AddFile);
                self.set_focus(Act::FilePath);
            }
            Act::Cancel => self.go(Screen::Books),
            Act::Entry(i) => {
                let picker = &mut self.books.picker;
                let Some(entry) = picker.entries.get(i).cloned() else {
                    return;
                };
                self.books.file_problem = None;
                if entry.is_folder {
                    let folder = (!entry.path.as_os_str().is_empty()).then_some(entry.path);
                    self.books.picker.open(folder);
                    self.set_focus(Act::Entry(0));
                } else {
                    picker.path.set(&entry.path.to_string_lossy());
                    self.set_focus(Act::SumUpFile);
                }
            }
            // Enter in the box moves on to the button, past the note about Claude.
            Act::FilePath if !self.books.picker.path.is_blank() => match self.books.picker.chosen()
            {
                Some(path) if path.is_dir() => {
                    self.books.picker.open(Some(path));
                    self.books.picker.path.clear();
                    self.set_focus(Act::Entry(0));
                }
                _ => self.set_focus(Act::SumUpFile),
            },
            Act::SumUpFile => self.read_file(),
            _ => {}
        }
    }

    pub(super) fn retry_book(&mut self) {
        if let Some(ask) = self.books.ask.clone() {
            self.ask_for_book(ask);
        }
    }

    pub(super) fn book_stopped(&mut self) {
        if self.screen == Screen::AddFile {
            self.set_focus(Act::FilePath);
            return;
        }
        self.books.title.select_all();
        self.set_focus(Act::BookTitle);
    }

    fn ask_for_book(&mut self, ask: Ask) {
        let b = &mut self.books;
        b.summary = None;
        b.trouble = None;
        b.library = LibraryState::Fine;
        // The matches stay while one of them is being read, so the learner can come back.
        if !matches!(ask, Ask::Take(_)) {
            b.matches.clear();
        }
        b.asked = match &ask {
            Ask::Find { title, .. } | Ask::Web { title, .. } => title.clone(),
            Ask::Take(book) => book.title.clone(),
            Ask::Text(text) => text.title.clone(),
        };
        b.ask = Some(ask.clone());
        let library = b.shelves.clone();
        let summariser = b.summariser.clone();

        self.start(Some(Screen::Books), move |cancel, on| {
            let from_library = |book: &Match, on: &mut dyn FnMut(Progress)| {
                on(Progress::Doing("Fetching the book from Project Gutenberg"));
                let text = library.text_of(book).map_err(Trouble::Library)?;
                if cancel.is_cancelled() {
                    return Err(Trouble::Claude(Problem::Stopped));
                }
                let from = MadeFrom::Library;
                summariser.from_text(&book.title, Some(&book.author), &text, from, cancel, on)
            };
            let (result, state) = match &ask {
                Ask::Find { title, author } => match library.search(title, author) {
                    Ok(found) => match found.as_slice() {
                        [only] if only.exact => (from_library(only, on), LibraryState::Fine),
                        _ => return Done::Shelf(Shelf::Matches(found)),
                    },
                    Err(why) => {
                        let state = match why {
                            LibraryProblem::NoMatch => LibraryState::Fine,
                            LibraryProblem::Unreachable => LibraryState::Unreachable,
                        };
                        (summariser.from_web(title, author, cancel, on), state)
                    }
                },
                Ask::Take(book) => (from_library(book, on), LibraryState::Fine),
                Ask::Web { title, author } => (
                    summariser.from_web(title, author, cancel, on),
                    LibraryState::Fine,
                ),
                Ask::Text(t) => {
                    let author = t.author.as_deref();
                    let from = MadeFrom::File;
                    let summary = summariser.from_text(&t.title, author, &t.text, from, cancel, on);
                    (summary, LibraryState::Fine)
                }
            };
            Done::Shelf(match result {
                Ok(summary) => Shelf::Summed(Box::new(summary), state),
                Err(trouble) => Shelf::Trouble(trouble),
            })
        });
        self.doing(
            Screen::Books,
            match &self.books.ask {
                Some(Ask::Find { .. }) => "Looking in Project Gutenberg",
                Some(Ask::Take(_)) => "Fetching the book from Project Gutenberg",
                Some(Ask::Text(_)) => "Reading your book",
                _ => "Getting ready to search the web",
            },
        );
        self.point(Screen::Books, Act::Stop, Goal::Anchor);
    }

    pub(super) fn shelf_ready(&mut self, shelf: Shelf) {
        match shelf {
            Shelf::Matches(found) => {
                self.books.matches = found;
                self.point(Screen::Books, Act::Book(0), Goal::Anchor);
            }
            Shelf::Summed(summary, library) => {
                self.books.summary = Some(*summary);
                self.books.library = library;
                self.books.matches.clear();
                // A button that is always there, so the arrow keys scroll the summary.
                self.point(Screen::Books, Act::GetSummary, Goal::Anchor);
                self.animate(Screen::Books, Kind::Decode);
            }
            Shelf::Trouble(trouble) => {
                if let Trouble::Claude(problem) = &trouble
                    && self.needs_setup(problem)
                {
                    return;
                }
                self.books.trouble = Some(trouble);
                let next = if self.books.needs_a_file() {
                    Act::OwnFile
                } else {
                    Act::Retry
                };
                self.point(Screen::Books, next, Goal::Anchor);
            }
        }
    }

    fn read_file(&mut self) {
        let (Some(path), Some(reader)) = (self.books.picker.chosen(), self.books.files.clone())
        else {
            self.set_focus(Act::FilePath);
            return;
        };
        self.books.file_problem = None;
        self.start(Some(Screen::AddFile), move |cancel, _| {
            Done::FileRead(reader.read(&path, cancel))
        });
        self.doing(Screen::AddFile, "Reading the file");
        self.point(Screen::AddFile, Act::Stop, Goal::Focus);
    }

    pub(super) fn file_read(&mut self, result: Result<ReadyText, FileProblem>) {
        match result {
            Ok(text) => {
                if self.screen == Screen::AddFile {
                    self.show(Screen::Books);
                }
                self.ask_for_book(Ask::Text(text));
            }
            Err(problem) => {
                self.books.file_problem = Some(problem);
                self.books.picker.path.select_all();
                self.point(Screen::AddFile, Act::FilePath, Goal::Focus);
            }
        }
    }
}
