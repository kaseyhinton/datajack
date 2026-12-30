//! What the review games show.

use ratatui::style::{Modifier, Style};

use super::app::{Act, App, Screen};
use super::bar::bar;
use super::doc::Doc;
use super::game::{Find, Fix, Hunt, Play, Repair};
use super::story::{Who, debriefing};
use super::views::{button, trouble, waiting};
use crate::history::{self, PASS};
use crate::teach::{
    ATTACKS, Dumped, Game, HERE, LAYERS, LOST, Layer, QUESTIONS, Recall, Ruling, Source, Turn,
    signal,
};

/// What a game asks about, in words.
fn asks_about(source: Source, screen: Screen) -> &'static str {
    match (source, screen) {
        (Source::Summary, _) => "the short summary",
        (Source::Lesson, Screen::Books) => "the whole book summary",
        (Source::Lesson, _) => "the full lesson",
    }
}

/// The games to choose from, under a short summary.
pub fn arcade(app: &App, doc: &mut Doc) {
    let side = app.side(app.screen);
    let now = history::now();
    doc.heading("Review games");
    if app.is_due(app.screen) {
        let style = doc.theme.good();
        doc.styled("Time for a review. Play before you read, because remembering first is what makes it stick.", style);
    } else {
        let wait = history::wait_until(app.next_review(app.screen), now);
        doc.note(&format!(
            "Best played {wait}, once you had time to forget a little. You can play now too."
        ));
    }
    let about = asks_about(app.source, app.screen);
    doc.note(&format!("They ask about {about}."));
    doc.pad();
    let color = doc.theme.action();
    let abouts = Game::ALL.map(|game| {
        let on_its_way = app.is_preparing(app.screen) && !side.bank.has(game, app.source);
        let ready = if on_its_way { " Getting it ready." } else { "" };
        let last = side.reviews.iter().rfind(|r| r.game == game);
        let last = last.map_or(String::new(), |r| format!(" Last time: {}%.", r.score));
        format!("{}{ready}{last}", game.about())
    });
    let games: Vec<_> = Game::ALL
        .into_iter()
        .zip(&abouts)
        .enumerate()
        .map(|(i, (game, about))| {
            let title = format!("[{}] {}", i + 1, game.name());
            (Act::Play(game), title, about.as_str(), color)
        })
        .collect();
    doc.choices(&games);
    let other = match app.source {
        Source::Summary => Source::Lesson,
        Source::Lesson => Source::Summary,
    };
    let other = format!("Play on {} instead", asks_about(other, app.screen));
    doc.buttons(&[button(app, Act::Source, &other)]);
    doc.pad();
}

pub fn game(app: &App, doc: &mut Doc) {
    let Some(play) = &app.play else {
        doc.buttons(&[button(app, Act::Leave, "Back to the summary")]);
        return;
    };
    let name = play.game.name().to_uppercase();
    doc.title(&name, doc.theme.heading());
    let about = asks_about(play.with.source, play.home);
    doc.note(&format!("{}, from {about}", app.title_on(play.home)));
    doc.blank();
    match play.game {
        Game::DeadSector => dead_sector(app, doc, play),
        Game::Blackout => blackout(app, doc, play),
        Game::Firewall => firewall(app, doc, play),
        Game::Uplink => uplink(app, doc, play),
        Game::Trojan => trojan(app, doc, play),
    }
    if let Some(problem) = play.problem.as_ref().filter(|_| app.waiting().is_none()) {
        doc.blank();
        trouble(app, doc, problem);
    }
    if app.waiting().is_some() {
        return;
    }
    doc.blank();
    if play.score.is_some() {
        let due = history::wait_until(app.next_review(play.home), history::now());
        doc.note(&format!("Next review: {due}."));
        doc.pad();
        doc.buttons(&[
            button(app, Act::Leave, "Back to the summary"),
            button(app, Act::Again, "Play again"),
        ]);
    } else {
        doc.buttons(&[button(app, Act::Leave, "Leave the game")]);
    }
}

/// A name, a percentage and a bar.
fn meter(doc: &mut Doc, name: &str, percent: u8) {
    let (heading, width) = (doc.theme.heading(), doc.inner().min(48));
    doc.styled(&format!("{name} {percent}%"), heading);
    let row = bar(&doc.theme, percent as f32 / 100.0, width);
    doc.push_plain(row);
}

/// How a game ended: a headline in the colour of the result, and what the others say to it.
fn outcome(doc: &mut Doc, play: &Play, score: u8, won: &str, lost: &str) {
    let good = score >= PASS;
    let (text, style) = match good {
        true => (won, doc.theme.good()),
        false => (lost, doc.theme.warn()),
    };
    doc.styled(text, style.add_modifier(Modifier::BOLD));
    doc.blank();
    let (who, text) = debriefing(play.game, good, play.played);
    says(doc, who, text);
    doc.blank();
}

/// Someone in the story, and what they say.
fn says(doc: &mut Doc, who: Who, text: &str) {
    let style = match who {
        Who::Hank => doc.theme.heading(),
        Who::Patch => doc.theme.good(),
        Who::Pip => doc.theme.warn(),
        Who::Null => doc.theme.bad(),
    };
    let name = format!("{:<7}", who.name());
    doc.marked(&name, style, text, doc.theme.text());
}

/// The orders before a game.
fn orders(doc: &mut Doc, play: &Play) {
    let line = doc.theme.line();
    doc.card("Incoming message", line, |doc| {
        doc.new_text(|doc| {
            for (i, (who, text)) in play.orders.iter().enumerate() {
                if i > 0 {
                    doc.blank();
                }
                says(doc, *who, text);
            }
        })
    });
    doc.blank();
}

/// The orders before a file is opened, with a button once it is ready.
fn at_the_door(app: &App, doc: &mut Doc, play: &Play) {
    orders(doc, play);
    match play.is_dealt() {
        true => doc.buttons(&[button(app, Act::JackIn, "Jack in")]),
        false => waiting(app, doc, "Damage report"),
    }
}

// ---- Dead Sector Recovery ----

fn dead_sector(app: &App, doc: &mut Doc, play: &Play) {
    let Some(repair) = play.repair.as_ref().filter(|_| play.inside) else {
        return at_the_door(app, doc, play);
    };
    let gaps = &repair.file.gaps;
    if play.score.is_some() {
        return repaired(doc, play, repair);
    }
    meter(doc, "FILE INTEGRITY", repair.score());
    let damage = play.damage.name();
    doc.note(&format!(
        "Sector {} of {}. Damage: {damage}.",
        repair.at + 1,
        gaps.len()
    ));
    doc.blank();
    let gap = &gaps[repair.at];
    let (good, warn, line) = (doc.theme.good(), doc.theme.warn(), doc.theme.line());
    if let Some(fix) = repair.fix() {
        doc.edged("▎", good, |doc| {
            doc.new_text(|doc| doc.text(repair.file.restored(repair.at)))
        });
        doc.blank();
        match fix {
            Fix::Lost => doc.styled(&format!("LOST. The word was: {}", gap.word), warn),
            _ => doc.styled(&format!("RESTORED: {}", gap.word), good),
        }
        doc.blank();
        let last = repair.at + 1 == gaps.len();
        let next = if last {
            "See the result"
        } else {
            "Next sector"
        };
        doc.buttons(&[button(app, Act::NextQuestion, next)]);
        return;
    }
    let start = doc.lines.len();
    doc.edged("▎", line, |doc| {
        doc.new_text(|doc| doc.text(&repair.file.passage(repair.at, play.damage, repair.tried)))
    });
    let (here, lost) = (doc.theme.heading(), doc.theme.dim());
    doc.light(start, HERE, here);
    doc.light(start, LOST, lost);
    doc.blank();
    if repair.tried {
        doc.styled("Not that one. One more try, for half the points.", warn);
        doc.blank();
    }
    let gone = |app| button(app, Act::DontKnow, "I don't know");
    if gap.choices.is_empty() {
        let label = format!("What was at {HERE}{HERE}{HERE}? Type it in full");
        doc.input(Act::Answer, None, &label, &play.input, "");
        doc.pad();
        doc.buttons(&[button(app, Act::CheckAnswer, "Restore it"), gone(app)]);
    } else {
        doc.note("Which word joins these ideas?");
        doc.pad();
        for (i, word) in gap.choices.iter().enumerate() {
            let text = doc.theme.text();
            doc.row(Act::Choice(i), &format!("[{}] {word}", i + 1), text);
        }
        doc.blank();
        doc.buttons(&[gone(app)]);
    }
}

fn repaired(doc: &mut Doc, play: &Play, repair: &Repair) {
    let score = repair.score();
    outcome(
        doc,
        play,
        score,
        "SECTORS RECOVERED.",
        "SECTORS STILL DEAD.",
    );
    meter(doc, "FILE INTEGRITY", score);
    doc.blank();
    for (gap, fix) in repair.file.gaps.iter().zip(&repair.fixes) {
        let (mark, style, what) = match fix {
            Fix::Clean => ("■ ", doc.theme.good(), "restored"),
            Fix::Patched => ("◧ ", doc.theme.warn(), "restored the second time"),
            Fix::Lost => ("□ ", doc.theme.warn(), "lost"),
        };
        let text = doc.theme.text();
        doc.marked(mark, style, &format!("{}: {what}", gap.word), text);
    }
}

// ---- Blackout ----

fn blackout(app: &App, doc: &mut Doc, play: &Play) {
    if let Some(dumped) = &play.dumped {
        return dump_result(doc, play, dumped);
    }
    if app.waiting().is_some() {
        doc.note("What you remember");
        doc.text(&play.input.text());
        doc.blank();
        waiting(app, doc, "Reboot");
        return;
    }
    orders(doc, play);
    let hint = "Main ideas first, then why. Half sentences are fine.";
    doc.input(Act::Dump, None, "What do you remember?", &play.input, hint);
    doc.pad();
    doc.buttons(&[button(app, Act::CheckAnswer, "Send it")]);
}

fn dump_result(doc: &mut Doc, play: &Play, dumped: &Dumped) {
    let score = play.score.unwrap_or(0);
    outcome(
        doc,
        play,
        score,
        "POWER RESTORED.",
        "RUNNING ON BACKUP POWER.",
    );
    meter(doc, "MEMORY", score);
    doc.blank();
    let (good, warn, text) = (doc.theme.good(), doc.theme.warn(), doc.theme.text());
    doc.new_text(|doc| {
        for p in &dumped.points {
            let (mark, style) = match p.recall {
                Recall::Full => ("■ ", good),
                Recall::Partly => ("◧ ", warn),
                Recall::None => ("□ ", warn),
            };
            doc.marked(mark, style, &p.point, text);
            if p.recall == Recall::Partly && !p.missing.is_empty() {
                doc.marked("  Missing: ", warn, &p.missing, doc.theme.dim());
            }
        }
    });
    doc.blank();
    doc.note("■ remembered, ◧ partly, □ not there");
    if !dumped.mistakes.is_empty() {
        doc.blank();
        doc.card("Bad data", warn, |doc| {
            for mistake in &dumped.mistakes {
                doc.marked("- ", warn, mistake, doc.theme.text());
            }
        });
    }
}

// ---- Firewall ----

fn firewall(app: &App, doc: &mut Doc, play: &Play) {
    let busy = app.waiting().is_some();
    if play.layers.is_empty() {
        if busy {
            doc.note("Your claim");
            doc.text(&play.claim);
            doc.blank();
            waiting(app, doc, "NULL");
            return;
        }
        if play.refused.is_none() {
            orders(doc, play);
        }
        if let Some(why) = &play.refused {
            let warn = doc.theme.warn();
            doc.card("That will not hold a wall", warn, |doc| doc.text(why));
            doc.blank();
        }
        doc.input(
            Act::Answer,
            None,
            "Your claim",
            &play.input,
            "Such as: X matters more than Y, because...",
        );
        doc.pad();
        doc.buttons(&[button(app, Act::CheckAnswer, "Raise the firewall")]);
        doc.blank();
        doc.note("NULL attacks your claim three times. It gives in when you are right.");
        return;
    }
    if let (Some(verdict), Some(score)) = (&play.verdict, play.score) {
        outcome(doc, play, score, "FIREWALL HELD.", "FIREWALL BREACHED.");
        meter(doc, "FIREWALL", score);
        doc.blank();
        let good = doc.theme.good();
        doc.new_text(|doc| {
            doc.card("What is left of your claim", good, |doc| {
                doc.text(&play.claim);
                for (name, text) in verdict.parts() {
                    doc.blank();
                    doc.styled(name, doc.theme.heading());
                    doc.text(text);
                }
            })
        });
        doc.note("Added to your notes.");
        doc.blank();
        doc.pad();
    } else {
        doc.note("Your claim");
        doc.text(&play.claim);
        doc.blank();
    }
    let count = play.layers.len();
    for (i, layer) in play.layers.iter().enumerate() {
        let current = i + 1 == count && play.score.is_none();
        if current {
            doc.anchor = doc.lines.len();
        }
        attack(doc, i, layer, current);
        doc.blank();
    }
    if busy {
        doc.note("Your defence");
        doc.text(&play.input.text());
        doc.blank();
        waiting(app, doc, "NULL");
    } else if play.score.is_none() {
        doc.input(Act::Answer, None, "Your defence", &play.input, "");
        doc.pad();
        doc.buttons(&[
            button(app, Act::CheckAnswer, "Defend"),
            button(app, Act::DontKnow, "I have no answer"),
        ]);
        doc.blank();
        doc.note(
            "Its facts are not checked on the web. If one looks wrong, say so in your defence.",
        );
    }
}

fn attack(doc: &mut Doc, i: usize, layer: &Layer, current: bool) {
    let name = format!("Layer {} of {LAYERS}: {}", i + 1, ATTACKS[i].0);
    let (bad, text) = (doc.theme.bad(), doc.theme.text());
    if current {
        doc.new_text(|doc| doc.card(&name, bad, |doc| doc.text(&layer.attack)));
        return;
    }
    doc.note(&name);
    doc.marked("NULL  ", bad, &layer.attack, text);
    doc.marked("YOU   ", doc.theme.action(), &layer.defence, text);
    if let Some((ruling, why)) = &layer.ruling {
        let (word, style): (&str, Style) = match ruling {
            Ruling::Held => ("HELD  ", doc.theme.good()),
            Ruling::Cracked => ("CRACKED  ", doc.theme.warn()),
            Ruling::Broken => ("BREACHED  ", doc.theme.bad()),
        };
        doc.marked(word, style, why, text);
    }
}

// ---- Uplink ----

fn uplink(app: &App, doc: &mut Doc, play: &Play) {
    let busy = app.waiting().is_some();
    if play.turns.len() == 1 {
        if busy {
            doc.note("Your explanation");
            doc.text(&play.input.text());
            doc.blank();
            waiting(app, doc, "Pip");
            return;
        }
        match &play.refused {
            None => orders(doc, play),
            Some(why) => {
                let warn = doc.theme.warn();
                doc.card("Pip hears only static", warn, |doc| doc.text(why));
                doc.blank();
            }
        }
        let hint = "The main idea first, then why it is so. Half a dozen sentences is plenty.";
        doc.input(Act::Dump, None, "Explain it to Pip", &play.input, hint);
        doc.pad();
        doc.buttons(&[button(app, Act::CheckAnswer, "Send it")]);
        doc.blank();
        doc.note("Pip asks three questions about whatever is not clear yet.");
        return;
    }
    if let (Some(debrief), Some(score)) = (&play.debrief, play.score) {
        outcome(doc, play, score, "MESSAGE RECEIVED.", "SIGNAL TOO WEAK.");
        meter(doc, "SIGNAL", signal(&play.turns));
        doc.blank();
        let (good, warn) = (doc.theme.good(), doc.theme.warn());
        doc.new_text(|doc| {
            doc.card("What Pip will tell the next one", good, |doc| {
                doc.text(&debrief.read_back);
                if !debrief.look_up.is_empty() {
                    doc.blank();
                    doc.styled("Read this again", warn);
                    doc.text(&debrief.look_up);
                }
            })
        });
        doc.note("Added to your notes.");
        doc.blank();
        doc.pad();
    }
    let count = play.turns.len();
    for (i, turn) in play.turns.iter().enumerate() {
        let current = i + 1 == count && play.score.is_none();
        if current {
            doc.anchor = doc.lines.len();
        }
        exchange(doc, i, turn, current);
        doc.blank();
    }
    if busy {
        doc.note("Your answer");
        doc.text(&play.input.text());
        doc.blank();
        waiting(app, doc, "Pip");
    } else if play.score.is_none() {
        doc.input(Act::Answer, None, "Your answer", &play.input, "");
        doc.pad();
        doc.buttons(&[
            button(app, Act::CheckAnswer, "Tell Pip"),
            button(app, Act::DontKnow, "I don't know"),
        ]);
    }
}

fn exchange(doc: &mut Doc, i: usize, turn: &Turn, current: bool) {
    let (pip, text) = (doc.theme.warn(), doc.theme.text());
    let name = match i {
        0 => "Your explanation".to_string(),
        _ => format!(
            "Question {i} of {}: {}",
            QUESTIONS.len(),
            QUESTIONS[i - 1].0
        ),
    };
    if current {
        doc.new_text(|doc| doc.card(&name, pip, |doc| says(doc, Who::Pip, &turn.question)));
        return;
    }
    doc.note(&name);
    if i > 0 {
        doc.marked("PIP   ", pip, &turn.question, text);
    }
    doc.marked("YOU   ", doc.theme.action(), &turn.answer, text);
    if let Some((got, why)) = &turn.got {
        let (word, style) = match got {
            Recall::Full => ("CLEAR  ", doc.theme.good()),
            Recall::Partly => ("STATIC  ", doc.theme.warn()),
            Recall::None => ("LOST  ", doc.theme.bad()),
        };
        doc.marked(word, style, why, text);
    }
}

// ---- Trojan ----

fn trojan(app: &App, doc: &mut Doc, play: &Play) {
    let Some(hunt) = play.hunt.as_ref().filter(|_| play.inside) else {
        return at_the_door(app, doc, play);
    };
    if play.score.is_some() {
        return disinfected(doc, play, hunt);
    }
    meter(doc, "FILE TRUST", hunt.score());
    let count = hunt.statements.len();
    doc.note(&format!("Line {} of {count}.", hunt.at + 1));
    doc.blank();
    let statement = &hunt.statements[hunt.at];
    let lie = &statement.lie;
    let (good, warn, line) = (doc.theme.good(), doc.theme.warn(), doc.theme.line());
    if let Some(find) = hunt.find() {
        // The true line is the last thing the learner sees, never the false one.
        doc.edged("▎", good, |doc| doc.new_text(|doc| doc.text(&lie.truth)));
        doc.blank();
        let (right, wrong) = (lie.right(), &lie.wrong);
        match find {
            Find::Cleared => doc.styled("CLEAN. It says just that.", good),
            Find::Fixed | Find::Patched => doc.styled(&format!("DISINFECTED: {right}"), good),
            Find::Caught => doc.styled(&format!("CAUGHT, but it should say: {right}"), warn),
            Find::FalseAlarm => doc.styled("FALSE ALARM. This line was clean.", warn),
            Find::Missed => doc.styled(
                &format!("MISSED. NULL had put \"{wrong}\" where it says \"{right}\"."),
                warn,
            ),
        }
        if !lie.why.is_empty() {
            doc.text(&lie.why);
        }
        doc.blank();
        let next = match hunt.at + 1 == count {
            true => "See the result",
            false => "Next line",
        };
        doc.buttons(&[button(app, Act::NextQuestion, next)]);
        return;
    }
    let edge = if hunt.caught { warn } else { line };
    doc.edged("▎", edge, |doc| {
        doc.new_text(|doc| doc.text(&statement.shown()))
    });
    doc.blank();
    if !hunt.caught {
        doc.note("Is that true?");
        doc.pad();
        let text = doc.theme.text();
        doc.row(Act::Choice(0), "[1] Clean", text);
        doc.row(Act::Choice(1), "[2] Infected", text);
        doc.blank();
        return;
    }
    if hunt.tried {
        let hint = lie.hint();
        doc.styled(&format!("Not that. One more try: {hint}"), warn);
    } else {
        doc.styled("You found one.", good);
    }
    doc.blank();
    let label = format!("What should it say instead of \"{}\"?", lie.wrong);
    doc.input(Act::Answer, None, &label, &play.input, "");
    doc.pad();
    doc.buttons(&[
        button(app, Act::CheckAnswer, "Put it right"),
        button(app, Act::DontKnow, "I don't know"),
    ]);
}

fn disinfected(doc: &mut Doc, play: &Play, hunt: &Hunt) {
    let score = hunt.score();
    outcome(doc, play, score, "FILE CLEAN.", "FILE STILL INFECTED.");
    meter(doc, "FILE TRUST", score);
    doc.blank();
    doc.note("What the file really says");
    for (statement, find) in hunt.statements.iter().zip(&hunt.finds) {
        let (good, warn) = (doc.theme.good(), doc.theme.warn());
        let (mark, style, what) = match find {
            Find::Cleared => ("■ ", good, "clean"),
            Find::Fixed => ("■ ", good, "a lie, put right"),
            Find::Patched => ("◧ ", warn, "a lie, put right the second time"),
            Find::Caught => ("◧ ", warn, "a lie, found but not put right"),
            Find::FalseAlarm => ("□ ", warn, "clean, but you took it for a lie"),
            Find::Missed => ("□ ", warn, "a lie that got past you"),
        };
        doc.marked(mark, style, &statement.lie.truth, doc.theme.text());
        doc.marked("  ", style, what, doc.theme.dim());
    }
}
