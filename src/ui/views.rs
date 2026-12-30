//! What each screen shows.

use ratatui::style::{Modifier, Style};
use unicode_width::UnicodeWidthStr;

use super::app::{Act, App, Job, Screen, Section, Slot};
use super::bar::{bar, guess};
use super::books::LibraryState;
use super::doc::{Button, Doc, clip};
use super::motion::Motion;
use super::{game_views, practice_views};
use crate::books::{LibraryProblem, MadeFrom, Match, Summary, Trouble};
use crate::claude::{Problem, Progress, Status, WebPage, Writer, forced_writer};
use crate::history;
use crate::settings::WORD_LIMITS;
use crate::teach::{Explanation, Level, Research};

/// Builds the current screen for a given width.
pub fn build(app: &App, width: usize) -> Doc {
    let mut doc = Doc::new(app.theme, width, app.focus).spaced_for(app.view.height);
    doc.pad();
    match app.screen {
        Screen::Settings => settings(app, &mut doc),
        Screen::Saved => saved(app, &mut doc),
        Screen::Books => books(app, &mut doc),
        Screen::AddFile => add_file(app, &mut doc),
        Screen::Quiz => practice_views::quiz(app, &mut doc),
        Screen::Example => practice_views::example(app, &mut doc),
        Screen::Game => game_views::game(app, &mut doc),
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
    if app.focus == Act::Menu {
        return vec![
            ("Left/Right", "switch"),
            ("Enter", "go in"),
            ("Ctrl+Q", "quit"),
        ];
    }
    if app.waiting().is_some() {
        hints.push(("Esc", "stop"));
    } else if app.screen == Screen::AddFile {
        hints.extend([("Enter", "choose"), ("Esc", "back")]);
    } else if app.focus.has_lines() {
        hints.extend([("Enter", "new line"), ("Esc", "done")]);
    } else if app.focus == Act::Words {
        hints.push(("0-9", "most words"));
    } else {
        hints.push((
            "Enter",
            match app.focus {
                Act::Fold(section) if app.is_folded(app.screen, section) => "open",
                Act::Fold(_) => "fold",
                act if act.is_input() => "send",
                _ => "choose",
            },
        ));
    }
    let inside = matches!(app.screen, Screen::Quiz | Screen::Example | Screen::Game);
    if inside && app.waiting().is_none() && !app.focus.has_lines() {
        hints.push(("Esc", "back"));
    }
    if app.focus.is_item() || app.focus == Act::Words {
        hints.push(("Up/Down", "move"));
    }
    if matches!(app.focus, Act::Past(_)) {
        hints.push(("Del", "remove"));
    }
    if app.has_session(app.screen) && !app.focus.is_input() {
        hints.push(("o", "notes"));
        if let Some(section) = app.section_here() {
            let folded = app.is_folded(app.screen, section);
            hints.push(("c", if folded { "open" } else { "fold" }));
        }
    }
    let in_box = matches!(app.focus, Act::Notes | Act::FollowUp);
    if app.is_following_up(app.screen) && !in_box {
        hints.push(("Esc", "stop"));
    } else if app.has_menu_on_esc() {
        let back = app.tab() != app.screen;
        hints.push(("Esc", if back { "saved list" } else { "menu" }));
    }
    hints.push(("Tab", "next"));
    if app.view.lines > app.view.height {
        hints.push(("PgUp/PgDn", "scroll"));
    }
    hints.push(("Ctrl+Q", "quit"));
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
        "Such as: black holes, or how do vaccines work?",
    );
    doc.pad();
    doc.buttons(&[button(app, Act::Explain, "Explain it")]);
    doc.blank();
    doc.pad();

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
        doc.heading("Who is learning?");
        doc.pad();
        levels(app, doc);
        doc.note("What you learned before is under Saved, at the top.");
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
    if app.is_short(Screen::Learn) {
        let about = format!("Level {} of 5: {}", e.level.number(), e.level.name());
        let doubt = match e.research {
            Research::Pages(_) => None,
            _ => Some("Not researched on the web, so check anything important."),
        };
        recap(app, doc, &e.title, color, &about, doubt);
        return;
    }
    let open = !app.is_folded(Screen::Learn, Section::Main);
    let about = format!(
        "Level {} of 5: {}, {} steps",
        e.level.number(),
        e.level.name(),
        e.steps.len()
    );
    let main = Act::Fold(Section::Main);
    doc.fold(main, open, &e.title.to_uppercase(), color, &about);
    if open {
        doc.pad();
        let level = format!("Level {} of 5: {}", e.level.number(), e.level.name());
        doc.styled(&level, color);
        if let Some(meaning) = &e.meaning {
            doc.blank();
            doc.note(meaning);
        }
        doc.blank();
        practice_views::steps(app, doc, e);
        doc.blank();
        let mut row = Vec::new();
        if e.level.simpler().is_some() {
            row.push(button(app, Act::Simpler, "Simpler version"));
        }
        if e.level.deeper().is_some() {
            row.push(button(app, Act::Deeper, "Go deeper"));
        }
        doc.buttons(&row);
        doc.blank();
        doc.pad();
        sources(app, doc, &e.research);
    }
    doc.pad();
    side(app, doc, Screen::Learn);
}

/// Only the short summary of a topic or a book, and the learner's notes.
fn recap(app: &App, doc: &mut Doc, title: &str, color: Style, about: &str, doubt: Option<&str>) {
    doc.title(&title.to_uppercase(), color);
    doc.note(&format!("Short summary. {about}"));
    if let Some(doubt) = doubt {
        doc.styled(doubt, doc.theme.warn());
    }
    doc.blank();
    let text = doc.theme.text();
    let open = !app.is_folded(app.screen, Section::Main);
    let hidden = "Hidden, so you can try to remember them first.";
    doc.fold(
        Act::Fold(Section::Main),
        open,
        "The main points",
        text,
        hidden,
    );
    if open {
        doc.pad();
        doc.new_text(|doc| {
            for point in &app.side(app.screen).recap {
                doc.marked("■ ", color, point, text);
            }
        });
    }
    doc.blank();
    doc.pad();
    game_views::arcade(app, doc);
    doc.buttons(&[button(app, Act::Compact, "Show everything")]);
    doc.blank();
    notes(app, doc, app.screen);
}

/// The learner's follow-up questions and notes, under a topic or a book.
fn side(app: &App, doc: &mut Doc, screen: Screen) {
    let side = app.side(screen);
    let (action, text, warn) = (doc.theme.action(), doc.theme.text(), doc.theme.warn());
    doc.blank();
    for (i, exchange) in side.chat.iter().enumerate() {
        doc.latest = Some(doc.lines.len());
        let section = Section::FollowUp(i);
        let open = !app.is_folded(screen, section);
        let about = "Follow-up question";
        doc.fold(Act::Fold(section), open, &exchange.question, text, about);
        if open {
            doc.pad();
            doc.edged("▏", action, |doc| {
                doc.text(&exchange.answer);
                doc.pad();
                let used = exchange.research.pages();
                if used.is_empty() {
                    doc.note("From what Claude knows. No web page was opened for this answer.");
                }
                links(app, doc, used, app.first_page(screen, i));
            });
            doc.pad();
        }
        doc.blank();
    }
    if let Some(job) = app.job(Slot::FollowUp(screen)) {
        let border = action;
        doc.card(&side.asked, border, |doc| {
            loader(doc, job);
            doc.blank();
            doc.buttons(&[button(app, Act::StopAsking, "Stop")]);
        });
        doc.blank();
        doc.pad();
    }
    if let Some(problem) = &side.problem {
        let (what, next) = problem.message();
        doc.styled(&format!("{what} {next}"), warn);
        doc.pad();
    }
    doc.input(
        Act::FollowUp,
        app.hotkey(Act::FollowUp),
        "Ask a follow-up question",
        &side.question,
        "Such as: why does that happen?",
    );
    if !app.is_following_up(screen) {
        doc.pad();
        doc.buttons(&[button(app, Act::Ask, "Ask")]);
    }
    doc.blank();
    doc.pad();
    notes(app, doc, screen);
    if !app.is_following_up(screen) {
        doc.blank();
        let label = match side.recap.is_empty() {
            true => "Make a short summary",
            false => "Show the short summary",
        };
        doc.buttons(&[button(app, Act::Compact, label)]);
    }
}

fn notes(app: &App, doc: &mut Doc, screen: Screen) {
    let (side, text) = (app.side(screen), doc.theme.text());
    let open = !app.is_folded(screen, Section::Notes);
    let notes = side.notes.text();
    let first = notes.lines().find(|l| !l.trim().is_empty());
    let about = clip(
        first.unwrap_or("Nothing yet"),
        doc.inner().saturating_sub(5),
    );
    let section = Act::Fold(Section::Notes);
    doc.fold(section, open, "Your notes", text, &about);
    if open {
        doc.pad();
        let hint = "Anything you want to remember. It is saved as you type.";
        doc.input(Act::Notes, None, "", &side.notes, hint);
    }
}

/// Topics and books from before.
fn saved(app: &App, doc: &mut Doc) {
    doc.title("Pick up where you left off", doc.theme.heading());
    doc.blank();
    if app.past.is_empty() {
        doc.note("Nothing here yet. Every topic and book you open is kept here, with your notes and follow-up questions.");
        doc.blank();
    }
    let now = history::now();
    let due = app.past.iter().filter(|s| s.is_due(now)).count();
    if due > 0 {
        let what = if due == 1 {
            "One is"
        } else {
            &format!("{due} are")
        };
        let good = doc.theme.good();
        doc.styled(&format!("{what} ready for a review game."), good);
        doc.blank();
    }
    for (i, session) in app.past.iter().enumerate() {
        let color = doc.theme.text();
        doc.item(Act::Past(i), session.title(), &session.about(now), color);
    }
}

fn pages_used(app: &App, doc: &mut Doc, pages: &[WebPage]) {
    let (line, text) = (doc.theme.line(), doc.theme.text());
    let open = !app.is_folded(app.screen, Section::Sources);
    let count = pages.len();
    let about = format!("{count} web page{}", if count == 1 { "" } else { "s" });
    let section = Act::Fold(Section::Sources);
    doc.fold(section, open, "Where this came from", text, &about);
    if open {
        doc.pad();
        doc.edged("▏", line, |doc| {
            links(app, doc, pages, 0);
            doc.pad();
            doc.note("Choose a page to open it in your web browser.");
        });
    }
}

/// Web pages to open. `first` is the place of the first one among all those on the screen.
fn links(app: &App, doc: &mut Doc, pages: &[WebPage], first: usize) {
    for (i, page) in pages.iter().enumerate() {
        let act = Act::Page(first + i);
        doc.link(act, app.hotkey(act), &page.name, &page.url);
    }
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

/// The five levels to choose from, with the one in use marked.
fn levels(app: &App, doc: &mut Doc) {
    let levels = Level::ALL.map(|l| {
        let used = if l == app.settings.level {
            " (in use)"
        } else {
            ""
        };
        let title = format!("{} {}{used}", l.number(), l.name());
        (Act::Pick(l), title, l.who(), doc.theme.level(l))
    });
    doc.choices(&levels);
}

fn settings(app: &App, doc: &mut Doc) {
    let color = doc.theme.action();
    let name = |name: String, chosen: bool| match chosen {
        true => format!("{name} (in use)"),
        false => name,
    };

    doc.title("Who is learning?", doc.theme.heading());
    doc.note("Used for the next topic or book.");
    doc.blank();
    levels(app, doc);

    let length = match app.settings.most_words {
        Some(most) => format!("at most {most} words"),
        None => "set by the level".into(),
    };
    let about = format!(
        "{} writes. Movement: {}. Length: {length}.",
        app.settings.writer.name(),
        app.settings.motion.title().to_lowercase()
    );
    let open = app.shows_more;
    doc.fold(Act::More, open, "More settings", doc.theme.text(), &about);
    if !open {
        return;
    }
    doc.blank();

    doc.title("Which Claude model should write?", doc.theme.heading());
    doc.note("Haiku always reads long books first, to spare your plan.");
    if let Some(forced) = forced_writer() {
        let warn = doc.theme.warn();
        let say = format!(
            "DATAJACK_MODEL is set to \"{forced}\", so that is used whatever you choose here."
        );
        doc.styled(&say, warn);
    }
    doc.blank();
    let writers = Writer::ALL.map(|w| {
        let title = name(w.name().to_string(), w == app.settings.writer);
        (Act::Model(w), title, w.about(), color)
    });
    doc.choices(&writers);

    doc.title("How much should move?", doc.theme.heading());
    doc.blank();
    let motions = Motion::ALL.map(|m| {
        let title = name(m.title().to_string(), m == app.settings.motion);
        (Act::Motion(m), title, m.about(), color)
    });
    doc.choices(&motions);

    doc.title("How long may an answer be?", doc.theme.heading());
    doc.note("The most words in an explanation, a follow-up answer or a book summary.");
    let usual = "Empty: the level decides, from 150 words at level 1 to 700 at level 5";
    doc.input(Act::Words, None, "", &app.words, usual);
    let (good, warn) = (doc.theme.good(), doc.theme.warn());
    match app.words_asked() {
        Ok(None) => doc.note("No limit of your own. The level decides."),
        Ok(Some(most)) => doc.styled(&format!("In use: at most {most} words."), good),
        Err(()) => {
            let (low, high) = (WORD_LIMITS.start(), WORD_LIMITS.end());
            let say = format!("Type a number from {low} to {high}, or leave it empty.");
            doc.styled(&say, warn);
        }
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
    doc.pad();
    doc.buttons(&row);
    doc.blank();
    doc.pad();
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
        doc.note("Classic books can be read in full, for free. For newer ones, DataJack uses what the web says about them, or a file you add.");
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
    let open = !app.is_folded(Screen::Books, Section::Main);
    let by = s.author.as_ref().map(|a| format!("by {a}"));
    if app.is_short(Screen::Books) {
        let about = by.map_or("A book".into(), |by| format!("A book {by}"));
        let doubt = match s.made_from {
            MadeFrom::Memory => Some("From Claude's memory, not checked against the book."),
            MadeFrom::Web(_) => Some("From web pages about the book, not the book itself."),
            MadeFrom::Library | MadeFrom::File => None,
        };
        let color = doc.theme.heading();
        recap(app, doc, &s.title, color, &about, doubt);
        return;
    }
    let about = by.as_deref().unwrap_or("Summary");
    let (main, color) = (Act::Fold(Section::Main), doc.theme.heading());
    doc.fold(main, open, &s.title.to_uppercase(), color, about);
    if open {
        doc.pad();
        summary_text(app, doc, s);
    }
    doc.pad();
    side(app, doc, Screen::Books);
}

fn summary_text(app: &App, doc: &mut Doc, s: &Summary) {
    if let Some(author) = &s.author {
        doc.note(&format!(
            "by {author}. Level {} of 5: {}",
            s.level.number(),
            s.level.name()
        ));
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
    let border = doc.theme.action();
    doc.card(title, border, |doc| {
        loader(doc, job);
        doc.blank();
        doc.buttons(&[button(app, Act::Stop, "Stop")]);
    });
}

/// What Claude is doing, for how long, and a bar.
fn loader(doc: &mut Doc, job: &Job) {
    let seconds = job.started.elapsed().as_secs_f32();
    let mut right = format!("{}s", seconds as u64);
    let full = match job.progress {
        // The one kind of work where the app knows how much is left.
        Progress::Reading(done, all) if all > 0 => {
            right = format!("{}%  {right}", 100 * done / all);
            done as f32 / all as f32
        }
        // For the rest, a guess from how long such work usually takes. No number goes with it.
        _ => guess(
            seconds,
            match job.slot {
                Slot::FollowUp(_) => 8.0,
                Slot::Page(Screen::Learn) => 28.0,
                _ => 15.0,
            },
        ),
    };
    let width = doc.inner();
    let say = format!("> {}...", doing(&job.progress));
    let say = clip(&say, width.saturating_sub(right.len() + 2));
    let gap = width.saturating_sub(say.width() + right.len());
    doc.push_plain(vec![
        (say, doc.theme.heading()),
        (" ".repeat(gap), doc.theme.text()),
        (right, doc.theme.dim()),
    ]);
    doc.pad();
    let row = bar(&doc.theme, full, width);
    doc.push_plain(row);
}

/// What Claude is doing, in words for the learner.
fn doing(progress: &Progress) -> String {
    match progress {
        Progress::Thinking => "Getting ready to search the web".to_string(),
        Progress::Searching(words) => format!("Searching the web for: {words}"),
        Progress::Opening(url) => format!("Searching the web. Reading {}", site(url)),
        Progress::Writing => "Writing it up for you".to_string(),
        Progress::Doing(what) => what.to_string(),
        Progress::Reading(done, all) => {
            format!("Reading the whole book: {done} of {all} parts done")
        }
    }
}

/// The part of a web address that names the site.
fn site(url: &str) -> &str {
    let rest = url.split_once("://").map_or(url, |(_, rest)| rest);
    let host = rest.split('/').next().unwrap_or(rest);
    host.strip_prefix("www.").unwrap_or(host)
}
