//! Explains a topic.

use serde::Deserialize;
use serde_json::json;

use super::{count_words, keep_sentences, shaped, tidy};
use crate::claude::{Cancel, Claude, Problem, Progress, Request};

/// The most words a level 1 explanation may have.
const MAX_WORDS: usize = 200;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Explanation {
    /// The topic's name, spelled properly.
    pub title: String,
    /// Which meaning is covered, when the topic has several.
    pub meaning: Option<String>,
    pub text: String,
}

#[derive(Deserialize)]
struct Draft {
    title: String,
    meaning: String,
    text: String,
}

#[derive(Debug, Clone, Default)]
pub struct Explainer {
    claude: Claude,
}

impl Explainer {
    pub fn new(claude: Claude) -> Self {
        Explainer { claude }
    }

    /// Explains any topic or question in short, plain words.
    pub fn explain(
        &self,
        topic: &str,
        cancel: &Cancel,
        on_progress: &mut dyn FnMut(Progress),
    ) -> Result<Explanation, Problem> {
        let request = Request::new(first_prompt(topic)).schema(schema());
        let mut draft: Draft = shaped(&mut self.claude.ask(&request, cancel, on_progress)?)?;

        if count_words(&draft.text) > MAX_WORDS {
            let request = Request::new(shorter_prompt(&draft.text)).schema(schema());
            // If this fails the first draft is still good, only long.
            match self.claude.ask(&request, cancel, on_progress) {
                Ok(mut reply) => {
                    if let Ok(shorter) = shaped::<Draft>(&mut reply) {
                        draft.text = shorter.text;
                    }
                }
                Err(Problem::Stopped) => return Err(Problem::Stopped),
                Err(_) => {}
            }
        }
        let mut text = tidy(&draft.text);
        if count_words(&text) > MAX_WORDS {
            text = keep_sentences(&text, MAX_WORDS);
        }
        if text.is_empty() {
            return Err(Problem::Other("The explanation came back empty.".into()));
        }
        let meaning = tidy(&draft.meaning);
        Ok(Explanation {
            title: tidy(&draft.title),
            meaning: (!meaning.is_empty()).then_some(meaning),
            text,
        })
    }
}

fn schema() -> serde_json::Value {
    json!({
        "type": "object",
        "properties": {
            "title": {"type": "string", "description": "The name of the topic, 1 to 6 words, spelled properly. For a question, a short name for what it asks about."},
            "meaning": {"type": "string", "description": "Only if the words the learner typed have several well-known meanings: one short sentence that says which one this covers and names another. Otherwise an empty string."},
            "text": {"type": "string", "description": "The explanation."}
        },
        "required": ["title", "meaning", "text"]
    })
}

fn first_prompt(topic: &str) -> String {
    format!(
        "Explain the topic below to someone who has never met it.

How to write it:
- Aim for 120 to 160 words. Never more than {MAX_WORDS}.
- Start with one sentence that says what it is, or that answers the question.
- Use short sentences and everyday words, as if talking to a bright 12-year-old. Do not talk down.
- If you must use a special word, say what it means in the same sentence, the first time it appears. This includes words that experts think are common.
- Give one concrete example or comparison from daily life.
- Two to four short paragraphs, with an empty line between them. No lists, no headings.
- Be accurate. Leave out what you are not sure of.
- If the topic is misspelled, explain what was most likely meant. If it makes no sense at all, say so kindly and suggest what the learner could type.

The learner's topic:
<topic>
{topic}
</topic>"
    )
}

fn shorter_prompt(text: &str) -> String {
    format!(
        "This explanation has {} words. Rewrite it in at most 150 words. Keep the main idea, the example, the plain words, and the meaning of any special word. Put the result in \"text\"; \"meaning\" can be empty.

<explanation>
{text}
</explanation>",
        count_words(text)
    )
}
