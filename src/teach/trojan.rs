//! Trojan: statements about what was learnt, some of them made false by changing a few words.
//! Claude writes them once. Playing needs no Claude.

use std::ops::Range;

use serde::{Deserialize, Serialize};
use serde_json::json;

use super::games::{Cartridge, Cue, GameMaster, is_close, numbered, places_of, plain};
use super::{count_words, shaped, tidy};
use crate::claude::{Cancel, Problem, Request};

/// The most statements in one game.
const STATEMENTS: usize = 6;
/// Fewer than this is not a game.
const FEWEST: usize = 3;

/// A true statement, and one way to make it false.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Lie {
    pub truth: String,
    /// Where the words stand that are changed.
    place: Range<usize>,
    pub wrong: String,
    also_right: Vec<String>,
    /// Why the true statement is true.
    pub why: String,
}

impl Lie {
    /// The words that belong in the statement.
    pub fn right(&self) -> &str {
        &self.truth[self.place.clone()]
    }

    /// The statement with the wrong words in it.
    pub fn told(&self) -> String {
        let (before, after) = (
            &self.truth[..self.place.start],
            &self.truth[self.place.end..],
        );
        let mut wrong = self.wrong.chars();
        match wrong.next().filter(|_| before.is_empty()) {
            Some(first) => format!("{}{}{after}", first.to_uppercase(), wrong.as_str()),
            None => format!("{before}{}{after}", self.wrong),
        }
    }

    /// Whether an answer puts the statement right: the words themselves, or a longer answer with
    /// them in it.
    pub fn is_right(&self, answer: &str) -> bool {
        let (said, wrong) = (plain(answer), plain(&self.wrong));
        if said == wrong {
            return false;
        }
        let has = |words: &str| format!(" {said} ").contains(&format!(" {words} "));
        is_close(answer, self.right(), &self.also_right)
            || has(&plain(self.right())) && !has(&wrong)
    }

    /// The right words with their middle wiped.
    pub fn hint(&self) -> String {
        Cue::Ends.wipe(self.right(), super::HERE)
    }

    fn is_sound(&self) -> bool {
        let right = self.truth.get(self.place.clone());
        right.is_some_and(|r| !plain(r).is_empty() && plain(r) != plain(&self.wrong))
            && !plain(&self.wrong).is_empty()
    }
}

/// Whether a game can be played with these.
pub(super) fn are_sound(lies: &[Lie]) -> bool {
    lies.len() >= FEWEST && lies.iter().all(Lie::is_sound)
}

/// A statement as the learner gets to see it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Statement {
    pub lie: Lie,
    pub infected: bool,
}

impl Statement {
    pub fn shown(&self) -> String {
        match self.infected {
            true => self.lie.told(),
            false => self.lie.truth.clone(),
        }
    }
}

/// Picks the statements for one game, and which of them are false. Every round is different, and
/// the number of false ones changes too, so that counting them does not help.
pub fn plant(lies: &[Lie], round: usize) -> Vec<Statement> {
    let count = lies.len().min(STATEMENTS);
    let mut picked: Vec<&Lie> = (0..count)
        .map(|i| &lies[(round + i * lies.len() / count) % lies.len()])
        .collect();
    picked.sort_by_key(|l| scramble(&l.truth, round, 1));
    let false_ones = (count / 2 + scramble("", round, 2) as usize % 3).saturating_sub(1);
    let false_ones = false_ones.clamp(1, count.saturating_sub(1).max(1));
    picked.sort_by_key(|l| scramble(&l.truth, round, 3));
    let infected: Vec<&Lie> = picked[..false_ones].to_vec();
    picked.sort_by_key(|l| scramble(&l.truth, round, 1));
    let statements = picked.into_iter().map(|lie| Statement {
        infected: infected.contains(&lie),
        lie: lie.clone(),
    });
    statements.collect()
}

/// A number that looks random, but is always the same for the same text, round and use.
fn scramble(text: &str, round: usize, what_for: u8) -> u64 {
    let round = (round as u64).to_le_bytes();
    let bytes = text.bytes().chain(round).chain([what_for]);
    let mut n = bytes.fold(0xcbf2_9ce4_8422_2325_u64, |n, b| {
        (n ^ b as u64).wrapping_mul(0x0100_0000_01b3)
    });
    n ^= n >> 33;
    n = n.wrapping_mul(0xff51_afd7_ed55_8ccd);
    n ^ n >> 33
}

#[derive(Deserialize)]
struct DraftLies {
    lies: Vec<DraftLie>,
}

#[derive(Deserialize)]
struct DraftLie {
    statement: String,
    right: String,
    wrong: String,
    also_right: Vec<String>,
    why: String,
}

/// The two without the words they share at either end, so that "Moon's gravity" against "Sun's
/// gravity" only asks for the Moon.
fn without_shared(right: &str, wrong: &str) -> (String, String) {
    let mut a: Vec<&str> = right.split_whitespace().collect();
    let mut b: Vec<&str> = wrong.split_whitespace().collect();
    while a.len() > 1 && b.len() > 1 && plain(a[0]) == plain(b[0]) {
        a.remove(0);
        b.remove(0);
    }
    while a.len() > 1 && b.len() > 1 && plain(a[a.len() - 1]) == plain(b[b.len() - 1]) {
        a.pop();
        b.pop();
    }
    (a.join(" "), b.join(" "))
}

/// Keeps the statements that can really be changed the way it says.
fn find_lies(drafts: Vec<DraftLie>) -> Vec<Lie> {
    let mut lies: Vec<Lie> = Vec::new();
    for draft in drafts {
        let truth = tidy(&draft.statement);
        let (mut right, mut wrong) = (draft.right.trim(), draft.wrong.trim());
        let bare = without_shared(right, wrong);
        if places_of(&truth, &bare.0).len() == 1 {
            (right, wrong) = (&bare.0, &bare.1);
        }
        let mut places = places_of(&truth, right);
        // Standing there twice, one would give the other away.
        if right.is_empty() || places.len() != 1 || count_words(wrong) > 5 {
            continue;
        }
        let mut also_right = draft.also_right;
        also_right.retain(|w| plain(w) != plain(wrong) && plain(w) != plain(&draft.wrong));
        let lie = Lie {
            place: places.remove(0),
            wrong: wrong.to_string(),
            truth,
            also_right,
            why: tidy(&draft.why),
        };
        if lie.is_sound() && lies.iter().all(|l| l.truth != lie.truth) {
            lies.push(lie);
        }
    }
    lies
}

impl GameMaster {
    /// Writes true statements, each with a way to make it false.
    pub(super) fn forge(&self, with: &Cartridge, cancel: &Cancel) -> Result<Vec<Lie>, Problem> {
        let request = Request::new(forge_prompt(&with.passages(), &with.reader())).schema(json!({
            "type": "object",
            "properties": {"lies": {
                "type": "array",
                "items": {
                    "type": "object",
                    "properties": {
                        "statement": {"type": "string", "description": "The true statement, one sentence of at most 25 words."},
                        "right": {"type": "string", "description": "The one to three words that get changed, exactly as they stand in the statement."},
                        "wrong": {"type": "string", "description": "What stands there instead, and makes it false."},
                        "also_right": {"type": "array", "items": {"type": "string"}, "description": "Other words that would put it right just as well. Often empty."},
                        "why": {"type": "string", "description": "Why the true statement is true, in one sentence."}
                    },
                    "required": ["statement", "right", "wrong", "also_right", "why"]
                }
            }},
            "required": ["lies"]
        }));
        let mut reply = self.claude.ask(&request, cancel, &mut |_| {})?;
        let draft: DraftLies = shaped(&mut reply)?;
        let lies = find_lies(draft.lies);
        match are_sound(&lies) {
            true => Ok(lies),
            false => Err(Problem::Other("Too few statements came back.".into())),
        }
    }
}

fn forge_prompt(passages: &[String], reader: &str) -> String {
    let words: usize = passages.iter().map(|p| count_words(p)).sum();
    let count = (words / 18).clamp(6, 12);
    format!(
        "A learner read the material below. Later they play a game: they see statements about it, some true and some made false by changing a few words. They say which are false, and what the changed words should be. Write {count} true statements, and for each one a change that makes it false.

- Each statement is one plain sentence about a main idea: a cause, an effect, a contrast, a condition, or a number that matters. It is true according to the material, and clear without the other statements.
- Say it in other words than the material does, so that it tests whether the learner understood, not whether they recognise a sentence. Keep the material's own key terms.
- The change must turn the idea around: cause and effect swapped, more made less, or one thing taken for the one it is easily confused with. Someone who half remembers would believe it. Someone who understood sees that it cannot be so.
- The false statement must be plainly false according to the material, never half true or a matter of opinion. It must be good grammar, and not sound odd.
- Only one correction must make sense. Someone who knows the topic and sees which words are wrong can say the right ones. Do not just add or take away the word \"not\".
- The words in \"right\" stand only once in the statement.
- In \"also_right\", list every other way to say the right words there, such as a synonym. For a number, list it in digits and in words.
- \"why\" gives the reason, so that the learner understands it. It never mentions the false version, the statement or the passages.
- Cover different ideas. No statement may give away the answer to another one.

{}

{reader}",
        numbered(passages.to_vec()),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn draft(statement: &str, right: &str, wrong: &str) -> DraftLie {
        DraftLie {
            statement: statement.into(),
            right: right.into(),
            wrong: wrong.into(),
            also_right: vec!["less strong".into(), wrong.into()],
            why: "It is far away.".into(),
        }
    }

    fn lie(statement: &str, right: &str, wrong: &str) -> Lie {
        find_lies(vec![draft(statement, right, wrong)]).remove(0)
    }

    #[test]
    fn only_statements_that_can_be_changed_are_kept() {
        let kept = find_lies(vec![
            draft("The pull is weaker far away.", "weaker", "stronger"),
            draft("The pull is weaker far away.", "far", "near"),
            draft("Not in the statement.", "weaker", "stronger"),
            draft("Twice is twice too much.", "twice", "once"),
            draft("No change at all.", "change", "Change"),
            draft("Nothing to say.", "Nothing", " "),
        ]);
        assert_eq!(kept.len(), 1);
        assert_eq!(kept[0].told(), "The pull is stronger far away.");
        assert_eq!(kept[0].right(), "weaker");
        assert_eq!(lie("Heat rises.", "Heat", "cold").told(), "Cold rises.");
    }

    #[test]
    fn a_correction_may_be_short_or_long_but_never_the_wrong_word() {
        let pull = lie("The pull is weaker far away.", "weaker", "stronger");
        for right in ["weaker", "Weeker", "less strong", "the pull is weaker"] {
            assert!(pull.is_right(right), "{right}");
        }
        for wrong in ["", "stronger", "weaker, not stronger", "gone"] {
            assert!(!pull.is_right(wrong), "{wrong}");
        }
        assert_eq!(pull.hint(), "we▓▓er");
        // One letter apart, and still the wrong word.
        let gas = lie("Leaves absorb light.", "absorb", "adsorb");
        assert!(gas.is_right("absorb") && !gas.is_right("adsorb"));
        // Words that both have need not be typed.
        let cause = lie(
            "It is the Moon's gravity.",
            "Moon's gravity",
            "Sun's gravity",
        );
        assert_eq!((cause.right(), cause.wrong.as_str()), ("Moon's", "Sun's"));
        for right in ["moon", "Moon's", "the Moon’s gravity"] {
            assert!(cause.is_right(right), "{right}");
        }
        assert!(!cause.is_right("the sun's gravity"));
        // The right words can hold the wrong ones.
        let sun = lie("It is less than half of it.", "less than half", "half");
        assert!(sun.is_right("less than half") && !sun.is_right("half"));
    }

    #[test]
    fn rounds_differ_and_the_number_of_lies_cannot_be_counted_on() {
        let lies: Vec<Lie> = (0..9)
            .map(|i| lie(&format!("Thing {i} is weaker."), "weaker", "stronger"))
            .collect();
        let mut counts = Vec::new();
        for round in 0..60 {
            let game = plant(&lies, round);
            assert_eq!(game.len(), STATEMENTS);
            assert_eq!(game, plant(&lies, round));
            assert_ne!(game, plant(&lies, round + 1));
            for (i, s) in game.iter().enumerate() {
                assert!(game[..i].iter().all(|other| other.lie != s.lie));
                assert_eq!(s.shown() == s.lie.truth, !s.infected);
            }
            counts.push(game.iter().filter(|s| s.infected).count());
        }
        counts.sort_unstable();
        counts.dedup();
        assert_eq!(counts, [2, 3, 4]);
        for count in 1..=3 {
            let game = plant(&lies[..count], 0);
            let infected = game.iter().filter(|s| s.infected).count();
            assert!(game.len() == count && infected >= 1 && (count == 1 || infected < count));
        }
    }
}
