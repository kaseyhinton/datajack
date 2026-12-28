//! What each screen shows.

use super::app::{Act, App, Screen};
use super::doc::{Button, Doc};
use crate::claude::{Progress, Status};

/// Builds the current screen for a given width.
pub fn build(app: &App, width: usize) -> Doc {
    let mut doc = Doc::new(app.theme, width, app.focus);
    match app.screen {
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
        "What do you want to learn about?",
        &app.topic,
        "Type a topic or a question",
    );
    doc.buttons(&[button(app, Act::Explain, "Explain it")]);
    doc.blank();

    if app.waiting().is_some() {
        doc.anchor = doc.lines.len();
        waiting(app, doc, &app.asked);
    } else if let Some(problem) = &app.problem {
        doc.anchor = doc.lines.len();
        let (what, next) = problem.message();
        let bad = doc.theme.bad();
        doc.card("Something went wrong", bad, |doc| {
            doc.text(&what);
            doc.text(&next);
            doc.blank();
            doc.buttons(&[button(app, Act::Retry, "Try again")]);
        });
    } else if let Some(e) = &app.explanation {
        doc.anchor = doc.lines.len();
        doc.heading(&e.title);
        if let Some(meaning) = &e.meaning {
            doc.note(meaning);
        }
        doc.blank();
        doc.text(&e.text);
    } else {
        doc.note("Anything goes: \"black holes\", \"How do vaccines work?\", \"jazz\".");
    }
}

/// Shown while Claude works.
fn waiting(app: &App, doc: &mut Doc, title: &str) {
    let Some(job) = app.waiting() else { return };
    let seconds = job.started.elapsed().as_secs();
    let doing = match &job.progress {
        Progress::Thinking => "Claude is thinking".to_string(),
        Progress::Searching(words) => format!("Searching the web for: {words}"),
        Progress::Opening(url) => format!("Searching the web. Opening {url}"),
    };
    let border = doc.theme.action();
    doc.card(title, border, |doc| {
        let dots = ".".repeat(1 + (job.started.elapsed().as_millis() / 400 % 3) as usize);
        doc.text(&format!("{doing}{dots}"));
        doc.note(&format!("{seconds} seconds"));
        doc.blank();
        doc.buttons(&[button(app, Act::Stop, "Stop")]);
    });
}
