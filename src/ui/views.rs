//! What each screen shows.

use ratatui::style::Modifier;

use super::app::{Act, App, Screen};
use super::books::LibraryState;
use super::brain;
use super::doc::{Button, Doc};
use super::motion::Motion;
use super::practice_views;
use crate::books::{LibraryProblem, MadeFrom, Match, Summary, Trouble};
use crate::claude::{Problem, Progress, Status, WebPage};
use crate::teach::{Explanation, Level, Research};

/// Builds the current screen for a given width.
pub fn build(app: &App, width: usize) -> Doc {
    let mut doc = Doc::new(app.theme, width, app.focus);
    match app.screen {
        Screen::Levels => levels(app, &mut doc),
        Screen::Books => books(app, &mut doc),
        Screen::AddFile => add_file(app, &mut doc),
        Screen::Quiz => practice_views::quiz(app, &mut doc),
        Screen::Example => practice_views::example(app, &mut doc),
        Screen::Setup => setup(app, &mut doc),
        Screen::Learn => learn(app, &mut doc),
    }
    doc
}

pub(super) fn button(app: &App, act: Act, label: &str) -> Button {
    Button {
        act,
        label: label.into(),
        key: app.hotkey(act),
    }
}

/// The keys that work right now, for the bottom line.
pub fn hints(app: &App) -> Vec<(&'static str, &'static str)> {
    let mut hints = Vec::new();
    if app.waiting().is_some() {
        hints.push(("Esc", "stop"));
    } else if app.screen == Screen::AddFile {
        hints.extend([("Enter", "choose"), ("Esc", "back")]);
    } else {
        hints.push((
            "Enter",
            if app.focus.is_input() {
                "send"
            } else {
                "choose"
            },
        ));
    }
    if matches!(app.screen, Screen::Quiz | Screen::Example) && app.waiting().is_none() {
        hints.push(("Esc", "back"));
    }
    if app.focus.is_item() {
        hints.push(("Up/Down", "move"));
    }
    hints.extend([("Tab", "next"), ("PgUp/PgDn", "scroll"), ("Ctrl+Q", "quit")]);
    hints
}

/// The command that installs Claude Code, and the program to type it in.
const INSTALL: (&str, &str) = if cfg!(windows) {
    ("PowerShell", "irm https://claude.ai/install.ps1 | iex")
} else {
    (
        "a terminal",
        "curl -fsSL https://claude.ai/install.sh | bash",
    )
};

fn setup(app: &App, doc: &mut Doc) {
    doc.title("Let's get Claude ready", doc.theme.heading());
    doc.blank();
    doc.text("DataJack needs Claude Code on your computer to research and write.");
    doc.blank();

    let border = doc.theme.action();
    let steps = |doc: &mut Doc, steps: &[(&str, Option<&str>)]| {
        for (i, (say, command)) in steps.iter().enumerate() {
            let text = doc.theme.text();
            doc.marked(&format!("{}. ", i + 1), doc.theme.action(), say, text);
            if let Some(command) = command {
                doc.blank();
                doc.marked("     ", text, command, doc.theme.good());
                doc.blank();
            }
        }
    };
    if app.status == Status::NotSignedIn {
        doc.card("Claude is installed, but not signed in", border, |doc| {
            steps(
                doc,
                &[
                    ("Open another terminal window. Leave this one open.", None),
                    ("Type this and press Enter:", Some("claude auth login")),
                    (
                        "Sign in on the web page that opens. DataJack never sees your password.",
                        None,
                    ),
                    ("Come back here and choose \"Check again\".", None),
                ],
            )
        });
    } else {
        let (program, command) = INSTALL;
        doc.card("Claude is not installed", border, |doc| {
            steps(
                doc,
                &[
                    (&format!("Open {program}. Leave this window open."), None),
                    ("Paste this and press Enter:", Some(command)),
                    ("Wait for it to say that Claude Code is installed.", None),
                    ("Come back here and choose \"Check again\".", None),
                ],
            )
        });
        doc.note("You also need a Claude plan that includes Claude Code. See https://claude.com/product/claude-code");
    }
    doc.blank();
    doc.buttons(&[button(app, Act::CheckAgain, "Check again")]);
    if app.busy() {
        doc.note("Looking for Claude...");
    } else if app.checks > 0 {
        let warn = doc.theme.warn();
        doc.styled(
            &format!("Checked {}: not ready yet.", times(app.checks)),
            warn,
        );
    }
}

fn times(n: usize) -> String {
    match n {
        1 => "once".into(),
        2 => "twice".into(),
        n => format!("{n} times"),
    }
}

fn learn(app: &App, doc: &mut Doc) {
    doc.input(
        Act::Topic,
        app.hotkey(Act::Topic),
        "What do you want to learn about?",
        &app.topic,
        "Type a topic or a question",
    );
    doc.buttons(&[button(app, Act::Explain, "Explain it")]);
    doc.blank();

    if app.waiting().is_some() {
        doc.anchor = doc.lines.len();
        waiting(app, doc, &app.asked);
        return;
    }
    if let Some(problem) = &app.problem {
        doc.anchor = doc.lines.len();
        trouble(app, doc, problem);
        doc.blank();
    }
    if let Some(e) = app.explanation() {
        if app.problem.is_none() {
            doc.anchor = doc.lines.len();
        }
        explanation(app, doc, e);
    } else if app.problem.is_none() {
        doc.note("Anything goes: \"black holes\", \"How do vaccines work?\", \"jazz\".");
    }
}

/// What went wrong, and what to do about it.
pub(super) fn trouble(app: &App, doc: &mut Doc, problem: &Problem) {
    let (what, next) = problem.message();
    let bad = doc.theme.bad();
    doc.card("Something went wrong", bad, |doc| {
        doc.text(&what);
        doc.text(&next);
        doc.blank();
        doc.buttons(&[button(app, Act::Retry, "Try again")]);
    });
}

fn explanation(app: &App, doc: &mut Doc, e: &Explanation) {
    let color = doc.theme.level(e.level);
    doc.title(&e.title.to_uppercase(), color);
    level_bar(doc, e.level);
    let mut row = Vec::new();
    if e.level.simpler().is_some() {
        row.push(button(app, Act::Simpler, "Simpler version"));
    }
    if e.level.deeper().is_some() {
        row.push(button(app, Act::Deeper, "Go deeper"));
    }
    doc.buttons(&row);
    if let Some(meaning) = &e.meaning {
        doc.blank();
        doc.note(meaning);
    }
    doc.blank();
    practice_views::steps(app, doc, e);
    doc.blank();
    sources(app, doc, &e.research);
}

fn pages_used(app: &App, doc: &mut Doc, pages: &[WebPage]) {
    let border = doc.theme.line();
    doc.card("Where this came from", border, |doc| {
        for (i, page) in pages.iter().enumerate() {
            let act = Act::Page(i);
            doc.link(act, app.hotkey(act), &page.name, &page.url);
        }
        doc.note("Choose a page to open it in your web browser.");
    });
}

/// The pages an answer was made from, or a clear mark that there are none.
fn sources(app: &App, doc: &mut Doc, research: &Research) {
    let why = match research {
        Research::Pages(pages) => return pages_used(app, doc, pages),
        Research::NothingFound => "Nothing useful was found on the web.",
        Research::NoWeb => "The web could not be reached.",
    };
    let warn = doc.theme.warn();
    doc.card("Not researched on the web", warn, |doc| {
        doc.text(&format!(
            "{why} This answer comes from what Claude already knows, so check anything important."
        ));
    });
}

/// Shows how deep a level is, in its colour and in words.
fn level_bar(doc: &mut Doc, level: Level) {
    let deep = level.number() as usize;
    doc.push(vec![
        ("■".repeat(deep), doc.theme.level(level)),
        ("□".repeat(5 - deep), doc.theme.line()),
        (
            format!(" Level {deep} of 5: {}", level.name()),
            doc.theme.level(level),
        ),
    ]);
}

fn levels(app: &App, doc: &mut Doc) {
    doc.title("How deep do you want to go?", doc.theme.heading());
    doc.blank();
    doc.note("Each level adds more detail and more advanced words. Your choice is used for the next topic you enter. You can change it at any time.");
    doc.blank();
    for level in Level::ALL {
        let mark = if level == app.settings.level {
            "  (your level)"
        } else {
            ""
        };
        doc.item(
            Act::Pick(level),
            &format!("{} {}{mark}", level.number(), level.name()),
            level.who(),
            doc.theme.level(level),
        );
    }
}

fn books(app: &App, doc: &mut Doc) {
    let b = &app.books;
    doc.title("Get the main ideas of a book", doc.theme.heading());
    doc.blank();
    let key = app.hotkey(Act::BookTitle);
    doc.input(
        Act::BookTitle,
        key,
        "Book title",
        &b.title,
        "Such as Frankenstein",
    );
    doc.input(
        Act::BookAuthor,
        None,
        "Author (if you know it)",
        &b.author,
        "",
    );
    let mut row = vec![button(app, Act::GetSummary, "Get summary")];
    if !b.needs_a_file() {
        row.push(button(app, Act::OwnFile, "Use my own file"));
    }
    doc.buttons(&row);
    doc.blank();
    doc.anchor = doc.lines.len();
    if app.waiting().is_some() {
        waiting(app, doc, &b.asked);
        return;
    }
    if let Some(trouble) = &b.trouble {
        book_trouble(app, doc, trouble);
        doc.blank();
    }
    if let Some(book) = b.chosen.as_ref().filter(|_| b.offers_both()) {
        quick_or_full(app, doc, book);
    } else if !b.matches.is_empty() {
        let count = b.matches.len();
        let title = if count == 1 {
            "Is this your book?"
        } else {
            "Pick your book"
        };
        let border = doc.theme.action();
        doc.card(title, border, |doc| {
            for (i, book) in b.matches.iter().enumerate() {
                let language = match language_name(&book.language) {
                    Some(name) => format!(", in {name}"),
                    None => String::new(),
                };
                let about = format!("by {}{language}", book.author);
                doc.item(Act::Book(i), &book.title, &about, doc.theme.text());
            }
            doc.buttons(&[button(
                app,
                Act::LookOnWeb,
                "None of these: look on the web",
            )]);
        });
        if count > 12 {
            doc.note(&format!(
                "{count} books match. Add the author's name to see fewer."
            ));
        }
    } else if let Some(summary) = &b.summary {
        book_summary(app, doc, summary);
    } else if b.trouble.is_none() {
        doc.note("Classic books come free from Project Gutenberg, and you choose between a quick summary and a full read. For newer books, DataJack uses what the web says about them, or a file you add.");
    }
}

/// Lets the learner weigh speed against accuracy before anything is sent to Claude.
fn quick_or_full(app: &App, doc: &mut Doc, book: &Match) {
    let border = doc.theme.action();
    doc.card("How should it be summed up?", border, |doc| {
        let bold = doc.theme.text().add_modifier(Modifier::BOLD);
        doc.styled(&book.title, bold);
        doc.note(&format!("by {}", book.author));
        doc.blank();
        doc.item(
            Act::QuickSummary,
            "Quick summary",
            "From what Claude remembers. Fast, but not checked against the book.",
            doc.theme.text(),
        );
        doc.item(
            Act::FullRead,
            "Full read",
            "Claude reads all of it first. Slower, and uses much more of your Claude plan.",
            doc.theme.text(),
        );
        let mut row = Vec::new();
        if !app.books.matches.is_empty() {
            row.push(button(app, Act::OtherBook, "Pick another book"));
        }
        row.push(button(app, Act::LookOnWeb, "Look on the web instead"));
        doc.buttons(&row);
    });
}

fn book_summary(app: &App, doc: &mut Doc, s: &Summary) {
    doc.title(&s.title.to_uppercase(), doc.theme.heading());
    if let Some(author) = &s.author {
        doc.note(&format!("by {author}"));
    }
    let (good, warn) = (doc.theme.good(), doc.theme.warn());
    match &s.made_from {
        MadeFrom::Library => doc.styled("Made from: the full text, from Project Gutenberg", good),
        MadeFrom::File => doc.styled("Made from: the full text, from your own file", good),
        MadeFrom::Memory => {
            doc.styled(
                "Made from: Claude's memory, not checked against the book",
                warn,
            );
            doc.note("It may leave things out or get details wrong.");
        }
        MadeFrom::Web(_) => {
            doc.styled(
                "Made from: web pages about the book, not the book itself",
                warn,
            );
            if app.books.library == LibraryState::Unreachable {
                doc.note("Project Gutenberg could not be reached. If this is a classic, try again later to use its full text.");
            }
        }
    }
    doc.blank();
    let quiet = doc.theme.heading();
    doc.new_text(|doc| {
        doc.styled("Short overview", quiet);
        doc.text(&s.overview);
        doc.blank();
        doc.styled("Main ideas", quiet);
        for idea in &s.ideas {
            let bold = doc.theme.text().add_modifier(Modifier::BOLD);
            doc.marked("■ ", doc.theme.good(), &idea.idea, bold);
            doc.marked("  ", bold, &idea.detail, doc.theme.text());
        }
    });
    doc.blank();
    match &s.made_from {
        MadeFrom::Web(pages) => pages_used(app, doc, pages),
        MadeFrom::Library => {
            doc.note("Not the book you meant?");
            doc.buttons(&[button(app, Act::LookOnWeb, "Look on the web instead")]);
        }
        MadeFrom::Memory => {
            doc.note("Want it checked against the book, or not the book you meant?");
            doc.buttons(&[
                button(app, Act::FullRead, "Read the whole book"),
                button(app, Act::LookOnWeb, "Look on the web instead"),
            ]);
        }
        MadeFrom::File => {}
    }
}

fn book_trouble(app: &App, doc: &mut Doc, trouble: &Trouble) {
    let (what, next) = match trouble {
        Trouble::Claude(problem) => problem.message(),
        Trouble::TooLittle => (
            "We could not find enough for a fair summary.".into(),
            "Check the title and author. If you own the book, add your own file and DataJack will read that.".into(),
        ),
        Trouble::NoWeb => (
            "The web could not be reached, so there is nothing to make a summary from.".into(),
            "Check your internet connection and try again, or add your own file.".into(),
        ),
        Trouble::Library(LibraryProblem::NoMatch) => (
            "Project Gutenberg lists this book, but has no text of it.".into(),
            "Pick another version, look on the web, or add your own file.".into(),
        ),
        Trouble::Library(LibraryProblem::Unreachable) => (
            "The book could not be fetched from Project Gutenberg.".into(),
            "Try again in a minute, or add your own file.".into(),
        ),
        Trouble::NotRemembered => (
            "Claude does not know this book well enough to sum it up from memory.".into(),
            "Choose a full read below, and Claude will read the book itself.".into(),
        ),
        Trouble::File(problem) => (problem.message().into(), "Choose another file.".into()),
    };
    let border = doc.theme.warn();
    doc.card("No summary yet", border, |doc| {
        doc.text(&what);
        doc.text(&next);
        if !app.books.can_retry() {
            return;
        }
        doc.blank();
        let mut row = vec![button(app, Act::Retry, "Try again")];
        if app.books.needs_a_file() {
            row.insert(0, button(app, Act::OwnFile, "Add your own file"));
        }
        doc.buttons(&row);
    });
}

/// The name of a language other than English.
fn language_name(code: &str) -> Option<String> {
    let name = match code.split(';').next().unwrap_or(code).trim() {
        "en" | "" => return None,
        "fr" => "French",
        "de" => "German",
        "es" => "Spanish",
        "it" => "Italian",
        "pt" => "Portuguese",
        "nl" => "Dutch",
        "fi" => "Finnish",
        "sv" => "Swedish",
        "da" => "Danish",
        "la" => "Latin",
        "el" | "grc" => "Greek",
        "zh" => "Chinese",
        "ja" => "Japanese",
        "ru" => "Russian",
        "pl" => "Polish",
        "hu" => "Hungarian",
        "eo" => "Esperanto",
        "tl" => "Tagalog",
        "ca" => "Catalan",
        other => return Some(format!("another language ({other})")),
    };
    Some(name.into())
}

fn add_file(app: &App, doc: &mut Doc) {
    let b = &app.books;
    doc.title("Add your own book", doc.theme.heading());
    doc.blank();
    if let Some(problem) = b.file_problem {
        let bad = doc.theme.bad();
        doc.card("This file cannot be read", bad, |doc| {
            doc.text(problem.message());
            doc.text("Choose another file below.");
        });
        doc.blank();
    }
    doc.input(
        Act::FilePath,
        None,
        "Choose a file from your computer",
        &b.picker.path,
        "Pick one from the list, or type, paste or drag it here",
    );
    doc.note("Files that work: e-book (EPUB), PDF and plain text (TXT).");
    let warn = doc.theme.warn();
    doc.styled(
        "The book's text will be sent to Claude to write the summary. Your file is not changed.",
        warn,
    );
    doc.blank();
    if app.waiting().is_some() {
        waiting(app, doc, "Your file");
        return;
    }
    doc.buttons(&[
        button(app, Act::SumUpFile, "Summarise this book"),
        button(app, Act::Cancel, "Cancel"),
    ]);
    doc.blank();
    match &b.picker.folder {
        Some(folder) => doc.note(&format!("In {}", folder.display())),
        None => doc.note("Drives on this computer"),
    }
    for (i, entry) in b.picker.entries.iter().enumerate() {
        let color = if entry.is_folder {
            doc.theme.action()
        } else {
            doc.theme.text()
        };
        let name = if entry.is_folder {
            format!("{} {}", '\u{25A1}', entry.name)
        } else {
            entry.name.clone()
        };
        doc.row(Act::Entry(i), &name, color);
    }
    if !b.picker.entries.iter().any(|e| !e.is_folder) {
        doc.note("There are no book files in this folder.");
    }
}

/// Shown while Claude works.
pub(super) fn waiting(app: &App, doc: &mut Doc, title: &str) {
    let Some(job) = app.waiting() else { return };
    let seconds = job.started.elapsed().as_secs();
    let doing = match &job.progress {
        Progress::Thinking => "Getting ready to search the web".to_string(),
        Progress::Searching(words) => format!("Searching the web for: {words}"),
        Progress::Opening(url) => format!("Searching the web. Reading {}", site(url)),
        Progress::Writing => "Writing it up for you".to_string(),
        Progress::Doing(what) => what.to_string(),
        Progress::Reading(done, all) => {
            format!("Reading the whole book: {done} of {all} parts done")
        }
    };
    let border = doc.theme.action();
    doc.card(title, border, |doc| {
        let motion = app.settings.motion;
        let time = job.started.elapsed().as_secs_f32();
        let time = match motion {
            Motion::Full => Some(time),
            Motion::Less => Some(time * 0.35),
            Motion::Off => None,
        };
        let color = doc
            .theme
            .level(app.level_in_use())
            .add_modifier(Modifier::BOLD);
        // Room for the whole picture, the words and the button, or just a strip.
        if app.view.height >= brain::HEIGHT + 12 && doc.inner() >= brain::WIDTH {
            let gap = " ".repeat((doc.inner() - brain::WIDTH) / 2);
            for mut row in brain::picture(&doc.theme, color, time) {
                row.insert(0, (gap.clone(), doc.theme.text()));
                doc.push(row);
            }
        } else {
            let width = doc.inner();
            doc.push(brain::strip(&doc.theme, color, time, width));
        }
        doc.blank();
        let dots = match motion {
            Motion::Off => 3,
            _ => 1 + (job.started.elapsed().as_millis() / 400 % 3) as usize,
        };
        let dots = ".".repeat(dots);
        doc.text(&format!("{doing}{dots}"));
        doc.note(&format!(
            "{seconds} second{}",
            if seconds == 1 { "" } else { "s" }
        ));
        doc.blank();
        doc.buttons(&[button(app, Act::Stop, "Stop")]);
    });
}

/// The part of a web address that names the site.
fn site(url: &str) -> &str {
    let rest = url.split_once("://").map_or(url, |(_, rest)| rest);
    let host = rest.split('/').next().unwrap_or(rest);
    host.strip_prefix("www.").unwrap_or(host)
}
