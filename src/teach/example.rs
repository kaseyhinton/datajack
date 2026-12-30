//! A solved problem to follow, and a similar one to try.

use serde::Deserialize;
use serde_json::json;

use super::quiz::numbered;
use super::{Explanation, Level, shaped, tidy};
use crate::claude::{Cancel, Claude, Problem, Progress, Request};

/// One solved step.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Move {
    pub done: String,
    pub why: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Example {
    pub problem: String,
    pub steps: Vec<Move>,
    /// A similar problem for the learner.
    pub yours: String,
    pub answer: String,
    /// How to get to that answer.
    pub working: String,
}

#[derive(Deserialize)]
struct DraftMove {
    done: String,
    why: String,
}

#[derive(Deserialize)]
struct Draft {
    suits: bool,
    problem: String,
    steps: Vec<DraftMove>,
    similar_problem: String,
    similar_answer: String,
    similar_working: String,
}

#[derive(Debug, Clone, Default)]
pub struct ExampleWriter {
    claude: Claude,
}

impl ExampleWriter {
    pub fn new(claude: Claude) -> Self {
        ExampleWriter { claude }
    }

    /// Writes a worked example, or gives None if the topic has nothing to solve or do.
    pub fn write(
        &self,
        about: &Explanation,
        cancel: &Cancel,
        on_progress: &mut dyn FnMut(Progress),
    ) -> Result<Option<Example>, Problem> {
        let text = |about: &str| json!({"type": "string", "description": about});
        let request = Request::new(prompt(about)).schema(json!({
            "type": "object",
            "properties": {
                "suits": {"type": "boolean", "description": "Whether the topic has something to solve or do. If false, leave everything else empty."},
                "problem": text("The problem, with everything needed to solve it."),
                "steps": {"type": "array", "items": {
                    "type": "object",
                    "properties": {
                        "done": text("What was done in this step, with the actual numbers, code or actions."),
                        "why": text("Why it was done.")
                    },
                    "required": ["done", "why"]
                }},
                "similar_problem": text("A similar problem for the learner, solved by the same steps."),
                "similar_answer": text("The answer to the similar problem, and nothing else."),
                "similar_working": text("How to get that answer, in one to four short sentences.")
            },
            "required": ["suits", "problem", "steps", "similar_problem", "similar_answer", "similar_working"]
        }));
        let mut reply = self.claude.ask(&request, cancel, on_progress)?;
        let draft: Draft = shaped(&mut reply)?;
        if !draft.suits {
            return Ok(None);
        }
        let example = Example {
            problem: tidy_code(&draft.problem),
            steps: draft
                .steps
                .iter()
                .map(|s| Move {
                    done: tidy_code(&s.done),
                    why: tidy(&s.why),
                })
                .filter(|s| !s.done.is_empty() && !s.why.is_empty())
                .collect(),
            yours: tidy_code(&draft.similar_problem),
            answer: tidy_code(&draft.similar_answer),
            working: tidy_code(&draft.similar_working),
        };
        let missing = [&example.problem, &example.yours, &example.answer]
            .iter()
            .any(|t| t.is_empty());
        if missing || example.steps.len() < 2 {
            return Err(Problem::Other("The example came back unfinished.".into()));
        }
        Ok(Some(example))
    }
}

/// Removes the marks around code, but keeps the code as it is: its spaces, "#" and "__" matter.
fn tidy_code(text: &str) -> String {
    let lines: Vec<&str> = text
        .lines()
        .filter(|l| !l.trim_start().starts_with("```"))
        .map(str::trim_end)
        .collect();
    let text = lines.join("\n").replace('`', "");
    text.trim_matches('\n').trim_end().to_string()
}

fn how_many(level: Level) -> &'static str {
    match level {
        Level::Elementary | Level::Moderate => "3 to 6 small steps",
        // Guidance that is too fine gets in the way of someone who knows the subject.
        Level::Advanced => "3 to 5 steps",
        Level::Professional | Level::Elite => {
            "2 to 4 larger steps, without the ones such a reader does in their head"
        }
    }
}

fn prompt(about: &Explanation) -> String {
    format!(
        "A learner has just read the explanation below, at level {} of 5: {}. {}

Write one worked example: a problem on this topic, fully solved, for them to follow before they try a similar one alone.

First decide whether the topic suits it. Maths, science with something to work out, coding and how-to topics do. Topics that are only facts, events, people or opinions do not. If there is nothing to solve or do, set \"suits\" to false and do not force one.

- Use one concrete problem. Pick it so that it uses the main idea of the explanation.
- Solve it in {}. Each step does one thing. Say what was done, with the actual values, and why.
- The last step gives the final answer.
- The similar problem must be solved by the same steps, with different values or details. It must have one clear answer that the learner can type in a line or two.
- Do not explain in the problem how to solve it.
- Match this level: use the kind of words the explanation uses, and a problem that such a learner could follow.
- Everything must be correct. Work out both answers, then check them a second way before you reply. For code, trace what it does line by line.
- Write plain text. No LaTeX, no headings, no bold. Write maths the way it is typed, such as 3 x 4 = 12 or x^2.

{}",
        about.level.number(),
        about.level.name(),
        about.level.reader(),
        how_many(about.level),
        numbered(about)
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn code_keeps_its_shape() {
        assert_eq!(
            tidy_code("Run:\n```python\nif __name__:\n    # hi\n    go()\n```\n"),
            "Run:\nif __name__:\n    # hi\n    go()"
        );
    }
}
