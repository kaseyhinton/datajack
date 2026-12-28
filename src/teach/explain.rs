//! Explains a topic.

use serde::Deserialize;
use serde_json::json;

use super::{Level, count_words, keep_sentences, shaped, tidy};
use crate::claude::{Cancel, Claude, Problem, Progress, Request};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Explanation {
    pub level: Level,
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

    /// Explains any topic or question at a level.
    ///
    /// `simpler` is the version one level down, if the learner has just read it.
    pub fn explain(
        &self,
        topic: &str,
        level: Level,
        simpler: Option<&Explanation>,
        cancel: &Cancel,
        on_progress: &mut dyn FnMut(Progress),
    ) -> Result<Explanation, Problem> {
        let max_words = level.max_words();
        let request = Request::new(first_prompt(topic, level, simpler)).schema(schema());
        let mut draft: Draft = shaped(&mut self.claude.ask(&request, cancel, on_progress)?)?;

        if count_words(&draft.text) > max_words {
            let request = Request::new(shorter_prompt(&draft.text, max_words)).schema(schema());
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
        if count_words(&text) > max_words {
            text = keep_sentences(&text, max_words);
        }
        if text.is_empty() {
            return Err(Problem::Other("The explanation came back empty.".into()));
        }
        let meaning = tidy(&draft.meaning);
        Ok(Explanation {
            level,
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

fn first_prompt(topic: &str, level: Level, simpler: Option<&Explanation>) -> String {
    let max = level.max_words();
    let before = simpler.map_or(String::new(), |e| {
        format!(
            "

The learner has just read the version below, one level down, and wants to go deeper. Keep to the same meaning of the topic. Add detail that it does not have, and move up to the more advanced words of this level. Do not repeat its examples or its sentences.
<simpler_version>
{}
</simpler_version>",
            e.text
        )
    });
    format!(
        "Explain the topic below at level {} of 5: {}. {}

How to write for this level:
{}

How to write at every level:
- Aim for {} to {} words. Never more than {max}.
- Start with one sentence that says what it is, or that answers the question.
- Short paragraphs, with an empty line between them. No lists, no headings.
- Be accurate. Leave out what you are not sure of.
- If the topic is misspelled, explain what was most likely meant. If it makes no sense at all, say so kindly and suggest what the learner could type.

The learner's topic:
<topic>
{topic}
</topic>{before}",
        level.number(),
        level.name(),
        level.who(),
        level.style(),
        max * 6 / 10,
        max * 8 / 10,
    )
}

fn shorter_prompt(text: &str, max: usize) -> String {
    format!(
        "This explanation has {} words. Rewrite it in at most {} words. Keep the main idea, the examples, the same kind of words, and the meaning of any special word it explains. Put the result in \"text\"; \"meaning\" can be empty.

<explanation>
{text}
</explanation>",
        count_words(text),
        max * 8 / 10
    )
}
