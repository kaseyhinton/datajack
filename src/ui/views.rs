//! What each screen shows.

use ratatui::style::Modifier;

use super::app::{Act, App, Screen};
use super::doc::{Button, Doc};
use crate::claude::{Progress, Status};
use crate::teach::{Explanation, Level, Research};

/// Builds the current screen for a given width.
pub fn build(app: &App, width: usize) -> Doc {
    let mut doc = Doc::new(app.theme, width, app.focus);
    match app.screen {
        Screen::Levels => levels(app, &mut doc),
        Screen::Setup => setup(app, &mut doc),
        Screen::Learn => learn(app, &mut doc),
    }
    doc
}

fn button(app: &App, act: Act, label: &str) -> Button {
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
    doc.heading("Let's get Claude ready");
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
    if app.job.is_some() {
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
        let (what, next) = problem.message();
        let bad = doc.theme.bad();
        doc.card("Something went wrong", bad, |doc| {
            doc.text(&what);
            doc.text(&next);
            doc.blank();
            doc.buttons(&[button(app, Act::Retry, "Try again")]);
        });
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

fn explanation(app: &App, doc: &mut Doc, e: &Explanation) {
    let color = doc.theme.level(e.level);
    doc.styled(&e.title.to_uppercase(), color.add_modifier(Modifier::BOLD));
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
    doc.text(&e.text);
    doc.blank();
    sources(app, doc, &e.research);
}

/// The pages an answer was made from, or a clear mark that there are none.
fn sources(app: &App, doc: &mut Doc, research: &Research) {
    let why = match research {
        Research::Pages(pages) => {
            let border = doc.theme.line();
            doc.card("Where this came from", border, |doc| {
                for (i, page) in pages.iter().enumerate() {
                    doc.link(
                        Act::Page(i),
                        app.hotkey(Act::Page(i)),
                        &page.name,
                        &page.url,
                    );
                }
                doc.note("Choose a page to open it in your web browser.");
            });
            return;
        }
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
    doc.heading("How deep do you want to go?");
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

/// Shown while Claude works.
fn waiting(app: &App, doc: &mut Doc, title: &str) {
    let Some(job) = app.waiting() else { return };
    let seconds = job.started.elapsed().as_secs();
    let doing = match &job.progress {
        Progress::Thinking => "Getting ready to search the web".to_string(),
        Progress::Searching(words) => format!("Searching the web for: {words}"),
        Progress::Opening(url) => format!("Searching the web. Reading {}", site(url)),
        Progress::Writing => "Writing it up for you".to_string(),
        Progress::Reading(done, all) => {
            format!("Reading the whole book: {done} of {all} parts done")
        }
    };
    let border = doc.theme.action();
    doc.card(title, border, |doc| {
        let dots = ".".repeat(1 + (job.started.elapsed().as_millis() / 400 % 3) as usize);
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
