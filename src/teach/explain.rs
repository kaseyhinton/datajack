//! Explains a topic.

use serde::{Deserialize, Serialize};
use serde_json::json;

use super::research::{Cited, HOW_TO_RESEARCH, Research, cited_schema};
use super::{Level, count_words, keep_sentences, shaped, tidy};
use crate::claude::{Cancel, Claude, Problem, Progress, Request};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Explanation {
    pub level: Level,
    /// The topic's name, spelled properly.
    pub title: String,
    /// Which meaning is covered, when the topic has several.
    pub meaning: Option<String>,
    /// The explanation, one main idea at a time.
    pub steps: Vec<Step>,
    /// Whether there is something to solve or do, so a worked example makes sense.
    pub has_example: bool,
    /// What the explanation was made from.
    pub research: Research,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Step {
    pub title: String,
    pub text: String,
}

impl Explanation {
    /// The whole explanation, without the names of its steps.
    pub fn text(&self) -> String {
        let texts: Vec<&str> = self.steps.iter().map(|s| s.text.as_str()).collect();
        texts.join("\n\n")
    }

    /// Everything there is to read, the names of the steps included.
    pub fn words(&self) -> usize {
        words_in(&self.steps)
    }
}

fn words_in(steps: &[Step]) -> usize {
    steps
        .iter()
        .map(|s| count_words(&s.title) + count_words(&s.text))
        .sum()
}

/// Tidies the steps, and cuts what goes past the most words at the end of a sentence.
fn fit(steps: Vec<Step>, max_words: usize) -> Vec<Step> {
    let mut left = max_words;
    let mut kept = Vec::new();
    for step in steps {
        let title = tidy(&step.title);
        let mut text = tidy(&step.text);
        let room = left.saturating_sub(count_words(&title));
        let whole = count_words(&text) <= room;
        if !whole {
            text = keep_sentences(&text, room);
        }
        if !text.is_empty() {
            left = room - count_words(&text);
            kept.push(Step { title, text });
        }
        if !whole {
            break;
        }
    }
    kept
}

#[derive(Deserialize)]
struct Draft {
    title: String,
    meaning: String,
    steps: Vec<Step>,
    has_example: bool,
    pages_used: Vec<Cited>,
}

#[derive(Deserialize)]
struct Shorter {
    steps: Vec<Step>,
}

#[derive(Debug, Clone, Default)]
pub struct Explainer {
    claude: Claude,
}

impl Explainer {
    pub fn new(claude: Claude) -> Self {
        Explainer { claude }
    }

    /// Researches any topic or question on the web, then explains it at a level.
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
        let max_words = self.claude.at_most(level.max_words());
        let request = Request::new(first_prompt(topic, level, max_words, simpler))
            .schema(schema())
            .web();
        let mut reply = self.claude.ask(&request, cancel, on_progress)?;
        let draft: Draft = shaped(&mut reply)?;
        let research = Research::check(&draft.pages_used, &reply);

        let mut steps = draft.steps;
        if words_in(&steps) > max_words {
            let request = Request::new(shorter_prompt(&steps, max_words)).schema(json!({
                "type": "object",
                "properties": {"steps": steps_schema()},
                "required": ["steps"]
            }));
            // If this fails the first draft is still good, only long.
            match self.claude.ask(&request, cancel, on_progress) {
                Ok(mut reply) => {
                    if let Ok(shorter) = shaped::<Shorter>(&mut reply) {
                        steps = shorter.steps;
                    }
                }
                Err(Problem::Stopped) => return Err(Problem::Stopped),
                Err(_) => {}
            }
        }
        let steps = fit(steps, max_words);
        if steps.is_empty() {
            return Err(Problem::Other("The explanation came back empty.".into()));
        }
        let meaning = tidy(&draft.meaning);
        Ok(Explanation {
            level,
            title: tidy(&draft.title),
            meaning: (!meaning.is_empty()).then_some(meaning),
            steps,
            has_example: draft.has_example,
            research,
        })
    }
}

fn schema() -> serde_json::Value {
    json!({
        "type": "object",
        "properties": {
            "title": {"type": "string", "description": "The name of the topic, 1 to 6 words, spelled properly. For a question, a short name for what it asks about."},
            "meaning": {"type": "string", "description": "Only if the words the learner typed have several well-known meanings: one short sentence that says which one this covers and names another. Otherwise an empty string."},
            "steps": steps_schema(),
            "has_example": {"type": "boolean", "description": "True if the topic has something to solve or do, as in maths, science with something to work out, coding or how-to topics, so that a solved problem would help. False for topics that are only facts, events, people or opinions."},
            "pages_used": cited_schema()
        },
        "required": ["title", "meaning", "steps", "has_example", "pages_used"]
    })
}

fn steps_schema() -> serde_json::Value {
    json!({
        "type": "array",
        "minItems": 1,
        "maxItems": 6,
        "description": "The explanation, in order.",
        "items": {
            "type": "object",
            "properties": {
                "title": {"type": "string", "description": "The step's one main idea, in 2 to 7 plain words."},
                "text": {"type": "string", "description": "The step itself."}
            },
            "required": ["title", "text"]
        }
    })
}

fn first_prompt(topic: &str, level: Level, max: usize, simpler: Option<&Explanation>) -> String {
    // A few words split over many steps would say nothing in each.
    let steps = match max {
        0..80 => "1 or 2",
        80..150 => "2 or 3",
        150..200 if level > Level::Elementary => "3 or 4",
        _ => level.steps(),
    };
    let before = simpler.map_or(String::new(), |e| {
        format!(
            "

The learner has just read the version below, one level down, and wants to go deeper. Keep to the same meaning of the topic. Add detail that it does not have, and move up to the more advanced words of this level. Do not repeat its examples or its sentences.
<simpler_version>
{}
</simpler_version>",
            e.text()
        )
    });
    format!(
        "Explain the topic below at level {} of 5: {}. {}

{HOW_TO_RESEARCH}

How to write for this level:
{}

How to write at every level:
- Aim for {} to {} words in all, step names included. Never more than {max}.
- Split it into {steps} steps. The learner sees one step at a time. Each step covers one main idea, and all the steps are about the same length.
- Each step builds only on the steps before it. Never use an idea or a special word that a later step explains, and never point ahead.
- The first step starts with one sentence that says what the topic is, or that answers the question.
- Read in a row, without their names, the steps must flow as one explanation. Do not number them, and do not repeat an earlier step.
- Short paragraphs, with an empty line between them. No lists, no headings inside a step.
- Be accurate. Leave out what you are not sure of.
- If the pages disagree on a main point, say so in the explanation: what the different claims are, and who makes them.
- Do not mention the search, or write web addresses, in the explanation.
- If the topic is misspelled, explain what was most likely meant. If it makes no sense at all, use a single step to say so kindly and suggest what the learner could type.

The learner's topic:
<topic>
{topic}
</topic>{before}",
        level.number(),
        level.name(),
        level.reader(),
        level.style(),
        max * 6 / 10,
        max * 8 / 10,
    )
}

fn shorter_prompt(steps: &[Step], max: usize) -> String {
    let text: Vec<String> = steps
        .iter()
        .map(|s| format!("<step name=\"{}\">\n{}\n</step>", s.title, s.text))
        .collect();
    format!(
        "This explanation has {} words. Rewrite it in at most {} words in all. Keep the same steps in the same order, the main idea, the examples, the same kind of words, and the meaning of any special word it explains. If it says that sources disagree, keep that.

<explanation>
{}
</explanation>",
        words_in(steps),
        max * 8 / 10,
        text.join("\n")
    )
}
