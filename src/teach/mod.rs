//! What Claude is asked to write for the learner.

mod example;
mod explain;
mod follow_up;
mod games;
mod level;
mod quiz;
pub(crate) mod research;
mod trojan;
mod uplink;

pub use example::{Example, ExampleWriter, Move};
pub use explain::{Explainer, Explanation, Step};
pub use follow_up::{Exchange, Subject, Tutor};
pub use games::Verdict as IceVerdict;
pub use games::{
    ATTACKS, Bank, Cartridge, Corrupted, Damage, Dumped, Game, GameMaster, HERE, LAYERS, LOST,
    Layer, Recall, Recalled, Ruling, Source, Strike, percent,
};
pub use level::Level;
pub use quiz::{Check, Question, Quizzer, Verdict};
pub use research::Research;
pub use trojan::{Lie, Statement, plant};
pub use uplink::{Debrief, QUESTIONS, Response, Turn, signal};

use serde::de::DeserializeOwned;

use crate::claude::{Problem, Reply};

/// Reads the shaped part of a reply.
pub(crate) fn shaped<T: DeserializeOwned>(reply: &mut Reply) -> Result<T, Problem> {
    let data = reply
        .data
        .take()
        .ok_or_else(|| Problem::Other(reply.text.clone()))?;
    serde_json::from_value(data).map_err(|_| Problem::Other("The answer came back garbled.".into()))
}

pub fn count_words(text: &str) -> usize {
    text.split_whitespace()
        .filter(|w| w.chars().any(char::is_alphanumeric))
        .count()
}

/// Keeps whole sentences, from the start, up to a number of words.
pub(crate) fn keep_sentences(text: &str, max_words: usize) -> String {
    let mut end = 0;
    let mut chars = text.char_indices().peekable();
    while let Some((i, c)) = chars.next() {
        let next_is_gap = chars.peek().is_none_or(|(_, n)| n.is_whitespace());
        if matches!(c, '.' | '!' | '?') && next_is_gap {
            let stop = i + c.len_utf8();
            if count_words(&text[..stop]) > max_words {
                break;
            }
            end = stop;
        }
    }
    text[..end].trim().to_string()
}

/// Removes marks that only make sense on a web page.
pub(crate) fn tidy(text: &str) -> String {
    let text = text.replace("**", "").replace("__", "").replace('`', "");
    let lines: Vec<&str> = text
        .lines()
        .map(|l| l.trim_start_matches('#').trim())
        .collect();
    let mut out = String::new();
    for line in lines {
        if line.is_empty() {
            if !out.is_empty() && !out.ends_with("\n\n") {
                out.push_str("\n\n");
            }
        } else {
            if !out.is_empty() && !out.ends_with('\n') {
                out.push('\n');
            }
            out.push_str(line);
        }
    }
    out.trim().to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_only_real_words() {
        assert_eq!(count_words("Water boils - at 100 degrees."), 5);
        assert_eq!(count_words(""), 0);
    }

    #[test]
    fn cuts_at_the_end_of_a_sentence() {
        let text = "One two three. Four 4.5 five! Six seven.";
        assert_eq!(keep_sentences(text, 100), text);
        assert_eq!(keep_sentences(text, 7), "One two three. Four 4.5 five!");
        assert_eq!(keep_sentences(text, 1), "");
    }

    #[test]
    fn tidies_web_page_marks() {
        assert_eq!(
            tidy("## Hello\n\n\n\n**Bold** `x`\nnext "),
            "Hello\n\nBold x\nnext"
        );
    }
}
