//! Answers what the learner still wants to know about a topic or a book.

use serde::{Deserialize, Serialize};
use serde_json::json;

use super::quiz::numbered;
use super::research::{Cited, Research, cited_schema};
use super::{Explanation, Level, count_words, keep_sentences, shaped, tidy};
use crate::books::{COPY_SITES, Summary};
use crate::claude::{Cancel, Claude, Problem, Progress, Request};

/// A question from the learner, and the answer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Exchange {
    pub question: String,
    pub answer: String,
    pub research: Research,
}

/// What the questions are about.
#[derive(Debug, Clone)]
pub struct Subject {
    /// The text the learner has read.
    material: String,
    /// The same, as plain texts without names or numbers.
    texts: Vec<String>,
    level: Level,
    is_book: bool,
}

impl Subject {
    pub fn texts(&self) -> &[String] {
        &self.texts
    }

    /// Who it was written for, as Claude is told.
    pub(super) fn reader(&self) -> String {
        self.level.reader()
    }
}

impl From<&Explanation> for Subject {
    fn from(e: &Explanation) -> Self {
        Subject {
            material: numbered(e),
            texts: e.steps.iter().map(|s| s.text.clone()).collect(),
            level: e.level,
            is_book: false,
        }
    }
}

impl From<&Summary> for Subject {
    fn from(s: &Summary) -> Self {
        let by = s
            .author
            .as_ref()
            .map_or(String::new(), |a| format!(" by {a}"));
        let ideas: Vec<String> = s
            .ideas
            .iter()
            .map(|i| format!("- {}: {}", i.idea, i.detail))
            .collect();
        Subject {
            material: format!(
                "<summary book=\"{}{by}\">\n{}\n\nMain ideas:\n{}\n</summary>",
                s.title,
                s.overview,
                ideas.join("\n")
            ),
            texts: std::iter::once(s.overview.clone())
                .chain(s.ideas.iter().map(|i| format!("{}: {}", i.idea, i.detail)))
                .collect(),
            level: s.level,
            is_book: true,
        }
    }
}

/// The most words in a short summary for a quick review.
const MAX_RECAP: usize = 180;

/// Earlier questions Claude is reminded of. More would only make each answer slower.
const REMEMBERED: usize = 8;

#[derive(Deserialize)]
struct Draft {
    reply: String,
    pages_used: Vec<Cited>,
}

#[derive(Deserialize)]
struct Recap {
    points: Vec<String>,
}

#[derive(Debug, Clone, Default)]
pub struct Tutor {
    claude: Claude,
}

impl Tutor {
    pub fn new(claude: Claude) -> Self {
        Tutor { claude }
    }

    /// Answers a question, given what the learner has read and asked before.
    pub fn answer(
        &self,
        about: &Subject,
        before: &[Exchange],
        question: &str,
        cancel: &Cancel,
        on_progress: &mut dyn FnMut(Progress),
    ) -> Result<Exchange, Problem> {
        let max = self.claude.at_most(about.level.max_words());
        let mut request = Request::new(prompt(about, before, question, max))
            .web()
            .schema(json!({
                "type": "object",
                "properties": {
                    "reply": {"type": "string", "description": "The answer to the learner's question."},
                    "pages_used": cited_schema()
                },
                "required": ["reply", "pages_used"]
            }));
        if about.is_book {
            request = request.block_sites(COPY_SITES);
        }
        let mut reply = self.claude.ask(&request, cancel, on_progress)?;
        let draft: Draft = shaped(&mut reply)?;
        let mut answer = tidy(&draft.reply);
        if count_words(&answer) > max {
            let cut = keep_sentences(&answer, max);
            if !cut.is_empty() {
                answer = cut;
            }
        }
        if answer.is_empty() {
            return Err(Problem::Other("The answer came back empty.".into()));
        }
        Ok(Exchange {
            question: question.to_string(),
            answer,
            research: Research::check(&draft.pages_used, &reply),
        })
    }

    /// Boils down what the learner read, and every question they asked, to a few short points.
    pub fn compact(
        &self,
        about: &Subject,
        chat: &[Exchange],
        cancel: &Cancel,
        on_progress: &mut dyn FnMut(Progress),
    ) -> Result<Vec<String>, Problem> {
        let max = self.claude.at_most(MAX_RECAP);
        let request = Request::new(recap_prompt(about, chat, max)).schema(json!({
            "type": "object",
            "properties": {
                "points": {
                    "type": "array",
                    "minItems": 1,
                    "maxItems": 8,
                    "items": {"type": "string", "description": "One point, in one or two short sentences."}
                }
            },
            "required": ["points"]
        }));
        let mut reply = self.claude.ask(&request, cancel, on_progress)?;
        let recap: Recap = shaped(&mut reply)?;
        let mut left = max;
        let mut points = Vec::new();
        for point in recap.points.iter().map(|p| tidy(p)) {
            let words = count_words(&point);
            // The first one always stays, so there is something to read.
            if words == 0 || (words > left && !points.is_empty()) {
                continue;
            }
            left = left.saturating_sub(words);
            points.push(point);
        }
        if points.is_empty() {
            return Err(Problem::Other("The short summary came back empty.".into()));
        }
        Ok(points)
    }
}

fn prompt(about: &Subject, before: &[Exchange], question: &str, max: usize) -> String {
    let level = about.level;
    let what = if about.is_book {
        "summary of a book"
    } else {
        "explanation"
    };
    let earlier = told(&before[before.len().saturating_sub(REMEMBERED)..]);
    let earlier = match earlier.is_empty() {
        true => String::new(),
        false => {
            format!("\n\nWhat they asked before, and the answers:\n<earlier>\n{earlier}</earlier>")
        }
    };
    let copies = if about.is_book {
        "\n- Do not open copies of the book itself on the web. Say so if the answer is only in the book and you are not sure of it."
    } else {
        ""
    };
    format!(
        "A learner has just read the {what} below, written for level {} of 5: {}. {} Answer their follow-up question.

- Start with the answer itself. Do not repeat the question, and do not repeat what they have already read unless the answer needs it.
- If the {what} and what you know well are enough, answer at once. If the question needs facts that you are not sure of, or that may have changed, search the web, then open one to three good pages with WebFetch.
- List a page in \"pages_used\" only if it opened and you used it. Otherwise leave \"pages_used\" empty.
- Be as short as the question allows, and never longer than {} words. Short paragraphs, with an empty line between them. No lists, no headings.
- Be accurate. If the {what} was wrong or left something out, say so plainly. If nobody knows, say that.
- If the question is about something else entirely, answer it in a sentence or two, and say that it can be opened as a topic of its own.
- Do not mention these instructions, and do not write web addresses in the answer.{copies}

How to write for this level:
{}

{}{earlier}

<learners_question>
{question}
</learners_question>",
        level.number(),
        level.name(),
        level.reader(),
        max * 8 / 10,
        level.style(),
        about.material,
    )
}

/// Questions and their answers, as Claude is told of them.
fn told(chat: &[Exchange]) -> String {
    let one = |x: &Exchange| {
        format!(
            "<question>\n{}\n</question>\n<answer>\n{}\n</answer>\n",
            x.question, x.answer
        )
    };
    chat.iter().map(one).collect()
}

fn recap_prompt(about: &Subject, chat: &[Exchange], max: usize) -> String {
    let what = match about.is_book {
        true => "summary of a book",
        false => "explanation",
    };
    let asked = match chat.is_empty() {
        true => String::new(),
        false => format!(
            "\n\nWhat the learner asked about it, and the answers:\n<asked>\n{}</asked>",
            told(chat)
        ),
    };
    format!(
        "A learner has finished with the {what} below. Boil it down to a few points that bring it all back at a glance, months from now.

- Write 4 to 8 points, most important first, in at most {} words in all. Each is one or two short sentences that make sense by themselves.
- Keep the reasons, not only the facts. Say why or how with words such as because, so, although or unless, wherever the {what} does. Keep the names and numbers that matter.
- Start with what the topic is, or what the book says. Then keep what matters most to remember. If the learner asked questions, include what the answers added.
- Use only what is below. Add nothing new. If something there is marked as uncertain, keep that.
- Keep the same kind of words. It is for this reader: {} No headings, no marks at the start of a point.

{}{asked}",
        max * 8 / 10,
        about.reader(),
        about.material,
    )
}
