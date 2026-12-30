//! What the reading, question and example screens show.

use ratatui::style::Modifier;

use super::app::{Act, App, Screen};
use super::doc::Doc;
use super::views::{button, trouble, waiting};
use crate::teach::{Check, Explanation, Level, Verdict};

/// The steps of an explanation, and what comes after them.
pub fn steps(app: &App, doc: &mut Doc, e: &Explanation) {
    let p = &app.practice;
    let (mark, color) = (depth_mark(e.level), doc.theme.level(e.level));
    doc.new_text(|doc| doc.edged(mark, color, |doc| step_text(app, doc, e)));
    doc.blank();
    let mut row = Vec::new();
    let mut after = Vec::new();
    let mut acts = Vec::new();
    app.reading_actions(e, &mut acts);
    for act in acts {
        match act {
            Act::Back => row.push(button(app, act, "Back")),
            Act::Next => row.push(button(app, act, "Next step")),
            Act::ReadMode if p.whole => row.push(button(app, act, "One step at a time")),
            Act::ReadMode => row.push(button(app, act, "Show it all at once")),
            Act::Example => after.push(button(app, act, "Follow a worked example")),
            _ => after.push(button(app, act, "Try quick questions")),
        }
    }
    doc.buttons(&row);
    if !after.is_empty() {
        doc.blank();
        doc.heading("What next?");
        doc.pad();
        doc.buttons(&after);
        if !e.has_example {
            doc.note("There is nothing to solve in this topic, so it has no worked example.");
        }
    }
}

/// The edge of the text grows heavier with every level.
fn depth_mark(level: Level) -> &'static str {
    ["▏", "▎", "▍", "▌", "▊"][level.number() as usize - 1]
}

fn step_text(app: &App, doc: &mut Doc, e: &Explanation) {
    let p = &app.practice;
    let count = e.steps.len();
    if p.shows_all(e) {
        for (i, step) in e.steps.iter().enumerate() {
            if i > 0 {
                doc.blank();
            }
            if count > 1 {
                doc.heading(&step.title);
            }
            doc.text(&step.text);
        }
    } else if let Some(step) = e.steps.get(p.step) {
        progress(doc, "Step", p.step, count);
        doc.pad();
        doc.heading(&step.title);
        doc.blank();
        doc.text(&step.text);
    }
}

/// "Step 2 of 5", with a mark for each step.
fn progress(doc: &mut Doc, what: &str, at: usize, count: usize) {
    let marks: String = (0..count)
        .map(|i| if i <= at { "■" } else { "□" })
        .collect();
    let (color, dim) = (doc.theme.good(), doc.theme.dim());
    doc.push_plain(vec![
        (marks, color),
        (format!("  {what} {} of {count}", at + 1), dim),
    ]);
}

pub fn quiz(app: &App, doc: &mut Doc) {
    let p = &app.practice;
    let topic = app.explanation().map_or("", |e| e.title.as_str());
    doc.title(&format!("Quick questions: {topic}"), doc.theme.heading());
    doc.blank();
    let Some(quiz) = &p.quiz else {
        if app.waiting().is_some() {
            waiting(app, doc, topic);
        } else if let Some(problem) = &p.quiz_problem {
            trouble(app, doc, problem);
            doc.buttons(&[button(app, Act::Leave, "Back to the explanation")]);
        }
        return;
    };
    let Some(question) = quiz.question() else {
        return results(app, doc);
    };

    progress(doc, "Question", quiz.at, quiz.questions.len());
    doc.blank();
    let bold = doc.theme.text().add_modifier(Modifier::BOLD);
    doc.new_text(|doc| doc.styled(&question.text, bold));
    doc.blank();
    if let Some(check) = quiz.check() {
        if !quiz.input.is_blank() {
            doc.note("Your answer");
            doc.text(&quiz.input.text());
            doc.blank();
        }
        doc.new_text(|doc| feedback(doc, check));
        doc.blank();
        let last = quiz.at + 1 == quiz.questions.len();
        let next = if last {
            "See how you did"
        } else {
            "Next question"
        };
        doc.buttons(&[
            button(app, Act::NextQuestion, next),
            button(app, Act::Leave, "Back to the explanation"),
        ]);
        return;
    }
    if app.waiting().is_some() {
        doc.note("Your answer");
        doc.text(&quiz.input.text());
        doc.blank();
        waiting(app, doc, topic);
        return;
    }
    doc.input(
        Act::Answer,
        None,
        "Your answer, in your own words",
        &quiz.input,
        "",
    );
    doc.pad();
    doc.buttons(&[
        button(app, Act::CheckAnswer, "Check my answer"),
        button(app, Act::DontKnow, "I don't know"),
    ]);
    if let Some(problem) = &p.quiz_problem {
        doc.blank();
        trouble(app, doc, problem);
    }
    doc.blank();
    doc.pad();
    doc.note("The explanation is hidden, because remembering is what makes it stick.");
    doc.pad();
    doc.buttons(&[button(app, Act::Leave, "Skip the questions")]);
}

fn feedback(doc: &mut Doc, check: &Check) {
    let (good, warn) = (doc.theme.good(), doc.theme.warn());
    let (title, border) = match check.verdict {
        Verdict::Right => ("You got it", good),
        Verdict::Partly => ("Partly there", warn),
        Verdict::Missed => ("Not yet", warn),
    };
    doc.card(title, border, |doc| {
        if !check.right.is_empty() {
            doc.styled("What you got right", good);
            doc.marked("+ ", good, &check.right, doc.theme.text());
        }
        if !check.missed.is_empty() {
            if !check.right.is_empty() {
                doc.blank();
            }
            doc.styled("What you missed, and why", warn);
            doc.marked("- ", warn, &check.missed, doc.theme.text());
        }
    });
}

fn results(app: &App, doc: &mut Doc) {
    let (Some(quiz), Some(e)) = (&app.practice.quiz, app.explanation()) else {
        return;
    };
    let count = quiz.questions.len();
    let again = quiz.read_again();
    let (good, action) = (doc.theme.good(), doc.theme.action());
    doc.styled(
        &format!("You got {} of {count} fully right.", quiz.right()),
        good,
    );
    doc.blank();
    if again.is_empty() {
        doc.text("There is nothing you need to read again.");
        doc.blank();
    } else {
        doc.card("Ideas to read again", action, |doc| {
            for step in again {
                if let Some(s) = e.steps.get(step) {
                    let about = format!("Step {} of {}", step + 1, e.steps.len());
                    doc.item(Act::ReadAgain(step), &s.title, &about, doc.theme.text());
                }
            }
            doc.note("Choose an idea to open it.");
        });
    }
    doc.buttons(&[
        button(app, Act::Leave, "Back to the explanation"),
        button(app, Act::Again, "Answer them again"),
    ]);
    doc.note("Your answers are not saved.");
}

pub fn example(app: &App, doc: &mut Doc) {
    let p = &app.practice;
    let topic = app.explanation().map_or("", |e| e.title.as_str());
    doc.title(&format!("Worked example: {topic}"), doc.theme.heading());
    doc.blank();
    let Some(lesson) = &p.lesson else {
        if app.waiting_on(Screen::Example).is_some() {
            waiting(app, doc, topic);
        } else if let Some(problem) = &p.lesson_problem {
            trouble(app, doc, problem);
            doc.buttons(&[button(app, Act::Leave, "Back to the explanation")]);
        }
        return;
    };
    let x = &lesson.example;
    let (border, good) = (doc.theme.action(), doc.theme.good());
    if lesson.trying {
        doc.new_text(|doc| doc.card("Now you try", border, |doc| doc.text(&x.yours)));
        doc.blank();
        doc.input(Act::Answer, None, "Your answer", &lesson.input, "");
        doc.pad();
        doc.buttons(&[
            button(app, Act::Compare, "Compare with the correct answer"),
            button(app, Act::LookBack, "Look back at the steps"),
        ]);
        doc.blank();
        if lesson.compared {
            doc.card("Compare", good, |doc| {
                doc.note("Your answer");
                if lesson.input.is_blank() {
                    doc.note("(nothing typed)");
                } else {
                    doc.text(&lesson.input.text());
                }
                doc.blank();
                doc.styled("The correct answer", good);
                doc.text(&x.answer);
                if !x.working.is_empty() {
                    doc.blank();
                    doc.note("How to get there");
                    doc.text(&x.working);
                }
            });
        }
        doc.buttons(&[button(app, Act::Leave, "Back to the explanation")]);
        return;
    }

    doc.card("The problem", border, |doc| doc.text(&x.problem));
    doc.blank();
    let count = x.steps.len();
    for (i, step) in x.steps.iter().enumerate().take(lesson.at + 1) {
        let newest = i == lesson.at;
        if newest {
            progress(doc, "Step", i, count);
        }
        let style = if newest {
            doc.theme.text().add_modifier(Modifier::BOLD)
        } else {
            doc.theme.text()
        };
        // The newest step comes last, so it is the one that decodes.
        doc.new_text(|doc| {
            doc.marked(&format!("{}. ", i + 1), good, &step.done, style);
            doc.marked("   Why: ", good, &step.why, doc.theme.dim());
        });
        doc.blank();
    }
    let mut row = Vec::new();
    if lesson.at > 0 {
        row.push(button(app, Act::Back, "Back"));
    }
    let last = lesson.at + 1 == count;
    let next = if last { "Now you try one" } else { "Next step" };
    row.push(button(app, Act::Next, next));
    doc.buttons(&row);
    doc.blank();
    doc.buttons(&[button(app, Act::Leave, "Back to the explanation")]);
}
