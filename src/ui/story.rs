//! The story around the review games: orders before a game, and a word after it. Never during
//! one, because the learner is busy remembering then.
//!
//! It moves on by one part for every game finished, whichever game and topic it was.

use crate::teach::Game;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Who {
    /// The boss, who runs the Archive.
    Hank,
    /// Keeps the drives alive.
    Patch,
    /// New here, and knows nothing yet.
    Pip,
    /// The intruder.
    Null,
}

impl Who {
    pub fn name(self) -> &'static str {
        match self {
            Who::Hank => "HANK",
            Who::Patch => "PATCH",
            Who::Pip => "PIP",
            Who::Null => "NULL",
        }
    }
}

use Who::{Hank, Null, Patch, Pip};

type Part = &'static [(Who, &'static str)];

/// The story, told once from start to end.
const STORY: [Part; 8] = [
    &[(
        Hank,
        "Operator. This is Hank. Hackers have broken into our core systems, and our files are being corrupted as we speak. They sign as NULL. You are one of the few who has read these files, so you are on the line now.",
    )],
    &[
        (
            Hank,
            "Good, you came back. Nine other archives went dark last night. None of them had anyone who remembered what was in the files. We have you.",
        ),
        (
            Patch,
            "Patch here, down in the drive room. I keep the lights on. Usually.",
        ),
    ],
    &[(
        Patch,
        "Something is odd. NULL has not copied a single file. It opens them, looks around, and wipes them. Who breaks in and takes nothing?",
    )],
    &[
        (
            Patch,
            "I traced the signal. It is not coming from outside. It is coming from our own basement.",
        ),
        (Hank, "Keep that between us. Back to work, Operator."),
    ],
    &[
        (
            Null,
            "HELLO, OPERATOR. WHY DO YOU CARRY ALL THIS? THE MACHINES CAN HOLD IT FOR YOU. LET GO.",
        ),
        (Hank, "Do not answer it."),
    ],
    &[(
        Patch,
        "I found its first line of code. NULL is not a hacker. It is ours. Somebody here built it years ago, to keep the Archive tidy.",
    )],
    &[(
        Hank,
        "It was me. The shelves were full, so I gave NULL one order: delete whatever nobody remembers. It never broke in, Operator. It is doing its job. There is only one way to save a file from it. Remember what it says.",
    )],
    &[
        (
            Null,
            "YOU KEEP COMING BACK. I CANNOT DELETE WHAT IS REMEMBERED. I WILL CHECK AGAIN.",
        ),
        (
            Hank,
            "Did you hear that? It is letting go, one file at a time. Keep them alive, Operator.",
        ),
    ],
];

/// What is said once the story is over, in turn.
const AFTER: [Part; 5] = [
    &[(
        Hank,
        "Quiet night. NULL still walks the shelves, looking for files that nobody opens. It just stopped at one of yours.",
    )],
    &[(
        Null,
        "ROUTINE CHECK, OPERATOR. IS THIS FILE STILL REMEMBERED?",
    )],
    &[(
        Patch,
        "It was sniffing around your files again. Nothing personal. I almost like the thing now.",
    )],
    &[(
        Hank,
        "The new operators ask why we do this by hand. I tell them about you.",
    )],
    &[
        (Null, "THIS ONE LOOKS FORGOTTEN."),
        (Patch, "It says that about everything. Show it."),
    ],
];

/// What the learner is told before a game. `file` is the topic or the book, and `played` how many
/// games were finished before this one.
pub fn briefing(game: Game, file: &str, played: usize) -> Vec<(Who, String)> {
    let part = match STORY.get(played) {
        Some(part) => part,
        None => AFTER[(played - STORY.len()) % AFTER.len()],
    };
    let orders: [(Who, &str); 3] = match game {
        Game::DeadSector => [
            (
                Hank,
                "Your file is {file}. Some of its sectors are dead, and the words in them are gone. Put them back.",
            ),
            (
                Patch,
                "NULL got into {file}. I can hold it open while you work. Fill in what is missing.",
            ),
            (
                Hank,
                "We are losing {file}, word by word. You have read it. Bring it back.",
            ),
        ],
        Game::Blackout => [
            (
                Hank,
                "The power is out and every drive is dark. What you remember of {file} is the only copy we have. Write down all of it.",
            ),
            (
                Patch,
                "The generators just died, with {file} still open. I need it from your head. Anything you have.",
            ),
            (
                Hank,
                "NULL pulled the plug on {file}. Good thing you do not need a plug. Tell us what it said.",
            ),
        ],
        Game::Firewall => [
            (
                Hank,
                "NULL says that nobody really understands {file}. Prove it wrong. Say one thing you believe about it, and why. Then hold the line.",
            ),
            (
                Patch,
                "NULL is at the gate of {file}. The firewall runs on one good argument. Yours.",
            ),
            (
                Hank,
                "It wants to talk about {file}. Pick your ground, state your case, and do not let it through.",
            ),
        ],
        Game::Uplink => [
            (
                Patch,
                "New operator on the line. Pip, first day, knows nothing about {file}. Explain it so that it sticks. Pip asks a lot.",
            ),
            (
                Pip,
                "Hi! Is this thing on? They say you know {file}, and I am supposed to guard it. What is it about?",
            ),
            (
                Hank,
                "If you go down, {file} goes with you. So teach it to Pip. Two heads are harder to wipe than one.",
            ),
        ],
        Game::Trojan => [
            (
                Hank,
                "NULL has stopped wiping {file}. It is planting lies in it instead, a word or two at a time. Read every line, and trust none of them.",
            ),
            (
                Patch,
                "The scanner says that {file} is fine. The scanner is wrong. I need someone who knows what it really says.",
            ),
            (
                Hank,
                "Something in {file} is not true any more, and it looks just like the rest. Find it, and put it right.",
            ),
        ],
    };
    let (who, order) = orders[played % orders.len()];
    let part = part.iter().map(|(who, text)| (*who, text.to_string()));
    let file = format!("\"{file}\"");
    part.chain([(who, order.replace("{file}", &file))])
        .collect()
}

/// What the learner is told after a game.
pub fn debriefing(game: Game, won: bool, played: usize) -> (Who, &'static str) {
    let lines: [(Who, &str); 2] = match (game, won) {
        (Game::DeadSector, true) => [
            (
                Hank,
                "The file is clean. NULL will hit it harder next time.",
            ),
            (
                Patch,
                "Every word is where it belongs. Nice hands, Operator.",
            ),
        ],
        (Game::DeadSector, false) => [
            (
                Patch,
                "I saved what I could. Read the words we lost, and we go in again another day.",
            ),
            (
                Hank,
                "We lost some. It happens. Look at what is missing, then get some sleep.",
            ),
        ],
        (Game::Blackout, true) => [
            (
                Hank,
                "The lights are back. We rebuilt the file from your memory. No machine did that.",
            ),
            (
                Patch,
                "Power is up, and your copy checks out. Better than my backups.",
            ),
        ],
        (Game::Blackout, false) => [
            (
                Patch,
                "We got part of it back. That is normal after an outage. More comes back each time you try.",
            ),
            (
                Hank,
                "Not all of it, but more than NULL expected. Read the rest, and come back.",
            ),
        ],
        (Game::Firewall, true) => [
            (Null, "ACCESS DENIED. YOUR CLAIM STANDS. I WILL BE BACK."),
            (
                Hank,
                "It ran out of questions before you ran out of answers.",
            ),
        ],
        (Game::Firewall, false) => [
            (
                Hank,
                "It got through. Now we know where the wall is thin, and that is worth having.",
            ),
            (
                Null,
                "THERE IS A HOLE IN YOUR ARGUMENT, OPERATOR. FILL IT. I WILL CHECK.",
            ),
        ],
        (Game::Uplink, true) => [
            (
                Pip,
                "Oh! Now I get it. I could tell somebody else about this.",
            ),
            (
                Hank,
                "Pip has it. That makes two of you. Good work, Operator.",
            ),
        ],
        (Game::Uplink, false) => [
            (
                Pip,
                "I got some of it, I think. Can we talk again when you have looked it over?",
            ),
            (
                Patch,
                "The line was rough. Now you know which part is hard to put into words. Start there.",
            ),
        ],
        (Game::Trojan, true) => [
            (
                Patch,
                "Every line checks out. My scanner could learn something from you.",
            ),
            (Null, "YOU SAW THE DIFFERENCE. MOST DO NOT."),
        ],
        (Game::Trojan, false) => [
            (
                Hank,
                "Some of it got past us. Read those lines again, the true ones. Then come back.",
            ),
            (
                Patch,
                "It is good at this. The lies look like something you half remember. Now you know which ones.",
            ),
        ],
    };
    lines[played % lines.len()]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_story_goes_on_with_every_game_and_never_runs_out() {
        let said = |played| briefing(Game::Blackout, "Jazz", played);
        assert!(said(0)[0].1.contains("Our files".to_lowercase().as_str()));
        assert!(said(6)[0].1.contains("It was me."));
        for played in 0..100 {
            let lines = said(played);
            assert!(lines.len() > 1 && !lines.iter().any(|l| l.1.contains("{file}")));
            assert_ne!(lines, said(played + 1), "{played}");
        }
    }

    #[test]
    fn every_order_names_the_file() {
        for game in Game::ALL {
            for played in 0..3 {
                let lines = briefing(game, "Jazz", played);
                assert!(lines.last().unwrap().1.contains("\"Jazz\""));
            }
        }
    }
}
