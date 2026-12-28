//! What each screen shows.

use super::app::{Act, App, Screen};
use super::doc::{Button, Doc};
use crate::claude::Progress;

/// Builds the current screen for a given width.
pub fn build(app: &App, width: usize) -> Doc {
    let mut doc = Doc::new(app.theme, width, app.focus);
    match app.screen {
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
    if app.job.is_some() {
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

fn learn(app: &App, doc: &mut Doc) {
    doc.input(
        Act::Topic,
        "What do you want to learn about?",
        &app.topic,
        "Type a topic or a question",
    );
    doc.buttons(&[button(app, Act::Explain, "Explain it")]);
    doc.blank();

    if app.job.is_some() {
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
    let Some(job) = &app.job else { return };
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
