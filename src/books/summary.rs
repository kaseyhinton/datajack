//! Sums up books, from their full text or from what the web says about them.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Mutex, mpsc};

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use super::{FileProblem, LibraryProblem};
use crate::claude::{Cancel, Claude, Model, Problem, Progress, Request, WebPage};
use crate::teach::research::{Cited, Research, cited_schema};
use crate::teach::{Level, count_words, keep_sentences, shaped, tidy};

/// What a summary was made from.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum MadeFrom {
    /// The full text, from Project Gutenberg.
    Library,
    /// The full text, from the learner's own file.
    File,
    /// Web pages about the book. The book itself was not read.
    Web(Vec<WebPage>),
    /// What Claude remembers of the book. Nothing was read or checked.
    Memory,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Summary {
    pub title: String,
    pub author: Option<String>,
    pub overview: String,
    pub ideas: Vec<Idea>,
    pub made_from: MadeFrom,
    /// Who it was written for.
    #[serde(default)]
    pub level: Level,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Idea {
    /// The idea in a few words.
    pub idea: String,
    /// What the book says about it.
    pub detail: String,
}

/// Why there is no summary.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Trouble {
    Claude(Problem),
    Library(LibraryProblem),
    File(FileProblem),
    /// The web says too little about the book for a fair summary.
    TooLittle,
    /// The web could not be reached.
    NoWeb,
    /// Claude does not know the book well enough to sum it up from memory.
    NotRemembered,
}

impl From<Problem> for Trouble {
    fn from(p: Problem) -> Self {
        Trouble::Claude(p)
    }
}

/// How much of a book Claude reads at once, in letters. About 17,000 words.
pub const PART: usize = 100_000;
/// Parts read at the same time.
const AT_ONCE: usize = 4;
/// Sites known for unofficial copies of books.
pub(crate) const COPY_SITES: &[&str] = &[
    "libgen.is",
    "libgen.rs",
    "libgen.li",
    "libgen.st",
    "z-lib.org",
    "z-lib.io",
    "z-library.sk",
    "singlelogin.re",
    "annas-archive.org",
    "annas-archive.li",
    "annas-archive.se",
    "annas-archive.gl",
    "pdfdrive.com",
    "pdfdrive.to",
    "oceanofpdf.com",
    "dokumen.pub",
    "vdoc.pub",
    "ebin.pub",
    "epdf.pub",
    "epdf.tips",
    "pdfcoffee.com",
    "kupdf.net",
    "scribd.com",
    "vk.com",
    "dokumen.tips",
    "bookfi.net",
    "b-ok.org",
];

#[derive(Debug, Clone, Default)]
pub struct Summariser {
    claude: Claude,
    level: Level,
}

#[derive(Deserialize)]
struct Draft {
    /// Only asked for when there is nothing to read.
    #[serde(default = "yes")]
    known: bool,
    overview: String,
    ideas: Vec<Idea>,
}

fn yes() -> bool {
    true
}

/// What the web says about a book.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WebNotes {
    pub title: String,
    pub author: Option<String>,
    pub notes: String,
    pub pages: Vec<WebPage>,
}

#[derive(Deserialize)]
struct WebDraft {
    title: String,
    author: String,
    enough: bool,
    notes: String,
    pages_used: Vec<Cited>,
}

impl Summariser {
    pub fn new(claude: Claude) -> Self {
        Summariser {
            claude,
            level: Level::default(),
        }
    }

    /// The same, writing for this level.
    pub fn at(mut self, level: Level) -> Self {
        self.level = level;
        self
    }

    /// Sums up a book from its full text, all of it.
    pub fn from_text(
        &self,
        title: &str,
        author: Option<&str>,
        text: &str,
        made_from: MadeFrom,
        cancel: &Cancel,
        on_progress: &mut dyn FnMut(Progress),
    ) -> Result<Summary, Trouble> {
        let parts = split(text, PART);
        let material = if let [whole] = parts.as_slice() {
            format!("The full text of the book:\n<book>\n{whole}\n</book>")
        } else {
            let notes = self.take_notes(title, &parts, cancel, on_progress)?;
            let count = notes.len();
            let all: String = notes
                .iter()
                .enumerate()
                .map(|(i, n)| format!("<part number=\"{}\" of=\"{count}\">\n{n}\n</part>\n", i + 1))
                .collect();
            format!(
                "Notes on the whole book, taken part by part, in order:\n<notes>\n{all}</notes>"
            )
        };
        on_progress(Progress::Writing);
        self.write(title, author, &material, made_from, cancel)
    }

    /// Sums up a book from what the web says about it.
    pub fn from_web(
        &self,
        title: &str,
        author: &str,
        cancel: &Cancel,
        on_progress: &mut dyn FnMut(Progress),
    ) -> Result<Summary, Trouble> {
        let found = self.gather(title, author, cancel, on_progress)?;
        on_progress(Progress::Writing);
        let material = format!(
            "Notes about the book, gathered from web pages. The book itself was not read:\n<notes>\n{}\n</notes>",
            found.notes
        );
        let made_from = MadeFrom::Web(found.pages);
        self.write(
            &found.title,
            found.author.as_deref(),
            &material,
            made_from,
            cancel,
        )
    }

    /// Sums up a well-known book from what Claude remembers. Quick, but nothing is checked.
    pub fn from_memory(
        &self,
        title: &str,
        author: &str,
        cancel: &Cancel,
    ) -> Result<Summary, Trouble> {
        let material = "There is no text to read. Write from what you remember of this book.
- Set \"known\" to false, and leave the rest empty, if you do not know this very book well, from its start to its end. Knowing the author, the title or the subject is not enough. Never guess at what the book is likely to say.
- Leave out any name, event or detail that you are not sure of. A shorter overview is better than a wrong one.";
        self.write(title, Some(author), material, MadeFrom::Memory, cancel)
    }

    /// Gathers free information about a book from the web, with the pages it came from.
    pub fn gather(
        &self,
        title: &str,
        author: &str,
        cancel: &Cancel,
        on_progress: &mut dyn FnMut(Progress),
    ) -> Result<WebNotes, Trouble> {
        let by = if author.trim().is_empty() {
            String::new()
        } else {
            format!("\n<author>{author}</author>")
        };
        let prompt = format!(
            "Gather what is freely available on the web about the book below, so that a fair summary of it can be written.

How to research:
- Search the web. Then open two to five of the most useful pages with WebFetch, all at once: an encyclopedia article, the author's or publisher's own page, serious reviews, interviews, published summaries.
- Do not open copies of the book itself: no PDF or e-book files, no sites that offer the whole text of a book that is under copyright. If a page turns out to be one, do not use it.
- List a page in \"pages_used\" only if it opened and you used it.

What to write in \"notes\", in 400 to 900 words, only from the pages:
- What kind of book it is, and what it is about.
- Its main ideas or arguments, or its plot, from the start of the book to the end.
- The examples, people and terms that matter most.

Set \"enough\" to false if you cannot find the book, if you cannot tell which book is meant, or if the pages say too little to cover its main ideas. A blurb alone is too little. Do not fill gaps from guesswork.

<title>{title}</title>{by}"
        );
        let request = Request::new(prompt).web().block_sites(COPY_SITES).schema(json!({
            "type": "object",
            "properties": {
                "title": {"type": "string", "description": "The book's title, spelled properly"},
                "author": {"type": "string", "description": "The author's name, or empty if unknown"},
                "enough": {"type": "boolean", "description": "Whether the pages say enough for a fair summary"},
                "notes": {"type": "string"},
                "pages_used": cited_schema()
            },
            "required": ["title", "author", "enough", "notes", "pages_used"]
        }));
        let mut reply = self.claude.ask(&request, cancel, on_progress)?;
        let draft: WebDraft = shaped(&mut reply)?;
        match Research::check(&draft.pages_used, &reply) {
            Research::NoWeb => Err(Trouble::NoWeb),
            Research::Pages(pages) if draft.enough && !draft.notes.trim().is_empty() => {
                Ok(WebNotes {
                    title: tidy(&draft.title),
                    author: Some(tidy(&draft.author)).filter(|a| !a.is_empty()),
                    notes: draft.notes,
                    pages,
                })
            }
            _ => Err(Trouble::TooLittle),
        }
    }

    /// Reads a long book part by part, several at a time. Every part gets notes, or it fails.
    pub fn take_notes(
        &self,
        title: &str,
        parts: &[&str],
        cancel: &Cancel,
        on_progress: &mut dyn FnMut(Progress),
    ) -> Result<Vec<String>, Problem> {
        on_progress(Progress::Reading(0, parts.len()));
        let next = AtomicUsize::new(0);
        let notes: Mutex<Vec<Option<String>>> = Mutex::new(vec![None; parts.len()]);
        // Stops the other readers when one fails.
        let halt = Cancel::default();
        let (tx, rx) = mpsc::channel::<Result<(), Problem>>();
        let mut outcome = Ok(());
        std::thread::scope(|s| {
            for _ in 0..AT_ONCE.min(parts.len()) {
                let tx = tx.clone();
                let (next, notes, halt) = (&next, &notes, &halt);
                s.spawn(move || {
                    loop {
                        let i = next.fetch_add(1, Ordering::Relaxed);
                        let Some(part) = parts.get(i) else { break };
                        let result = self.notes_on(title, part, i + 1, parts.len(), halt);
                        let failed = result.is_err();
                        let _ = tx.send(result.map(|n| notes.lock().unwrap()[i] = Some(n)));
                        if failed {
                            break;
                        }
                    }
                });
            }
            drop(tx);
            let mut done = 0;
            loop {
                match rx.recv_timeout(std::time::Duration::from_millis(50)) {
                    Ok(Ok(())) => {
                        done += 1;
                        on_progress(Progress::Reading(done, parts.len()));
                    }
                    Ok(Err(problem)) => {
                        // Later failures only follow from the first.
                        if outcome.is_ok() {
                            outcome = Err(problem);
                        }
                        halt.cancel();
                    }
                    Err(mpsc::RecvTimeoutError::Timeout) => {}
                    Err(mpsc::RecvTimeoutError::Disconnected) => break,
                }
                if cancel.is_cancelled() {
                    halt.cancel();
                }
            }
        });
        outcome?;
        if cancel.is_cancelled() {
            return Err(Problem::Stopped);
        }
        notes
            .into_inner()
            .unwrap()
            .into_iter()
            .collect::<Option<Vec<_>>>()
            .ok_or_else(|| Problem::Other("A part of the book could not be read.".into()))
    }

    fn notes_on(
        &self,
        title: &str,
        part: &str,
        number: usize,
        count: usize,
        halt: &Cancel,
    ) -> Result<String, Problem> {
        let prompt = format!(
            "Take notes on part {number} of {count} of the book \"{title}\". Someone else will use the notes from every part to write a summary of the whole book.

- Write 150 to 350 words of plain notes, in the order things appear.
- Cover the whole part evenly, up to its last page. Keep every turning point, the people or terms that matter, and how each thread is left when this part stops.
- If the text stops in the middle of something, just say what has happened so far. Do not guess.
- Use only what is in this part. Skip title pages, lists of contents, footnotes and adverts.

<part>
{part}
</part>"
        );
        let request = Request::new(prompt).model(Model::Reader);
        let ask = || self.claude.ask(&request, halt, &mut |_| {});
        let reply = match ask() {
            // One slip should not waste the parts already read.
            Err(Problem::Other(_) | Problem::Busy | Problem::TookTooLong) => ask()?,
            other => other?,
        };
        if reply.text.trim().is_empty() {
            return Err(Problem::Other("A part of the book came back empty.".into()));
        }
        Ok(reply.text)
    }

    fn write(
        &self,
        title: &str,
        author: Option<&str>,
        material: &str,
        made_from: MadeFrom,
        cancel: &Cancel,
    ) -> Result<Summary, Trouble> {
        let by = author.map_or(String::new(), |a| format!(" by {a}"));
        let from_memory = made_from == MadeFrom::Memory;
        let rule = if from_memory {
            "- Do not add praise or opinions of your own."
        } else {
            "- Use only the material below. Do not add facts, praise or opinions of your own."
        };
        // With a limit from the learner, the overview gets three fifths of the words.
        let limit = self.claude.word_limit();
        let usual = self.level.max_overview();
        let max_overview = limit.map_or(usual, |most| usual.min(most * 3 / 5));
        let (low, high) = (max_overview / 2, max_overview * 4 / 5);
        let ideas = match limit {
            Some(0..150) => "2 or 3",
            Some(150..400) => "3 to 5",
            _ if self.level == Level::Elementary => "3 to 5",
            _ => "5 to 8",
        };
        let whole = limit.map_or(String::new(), |most| {
            format!(
                "\n- Never write more than {} words in all, overview and ideas together.",
                most * 9 / 10
            )
        });
        let style = self.level.book_style();
        let prompt = format!(
            "Write a short summary of the book \"{title}\"{by} for someone who has not read it.

How to write it:
- \"overview\": {low} to {high} words, in short paragraphs with an empty line between them. Say what the book is about, then take the reader through it from start to end. Give the last third of the book its fair share, and say how it ends or what it concludes.
- \"ideas\": the {ideas} main ideas of the book, most important first. For a story, these are its themes and what it shows about them. \"idea\" is the idea in at most ten words. \"detail\" is one or two sentences on what the book says about it.
- {style}{whole}
{rule}

{material}"
        );
        let request = Request::new(prompt).schema(schema(from_memory));
        let mut reply = self.claude.ask(&request, cancel, &mut |_| {})?;
        let draft: Draft = shaped(&mut reply)?;
        if !draft.known {
            return Err(Trouble::NotRemembered);
        }
        let overview = keep_sentences(&tidy(&draft.overview), max_overview);
        let mut left = limit.map_or(usize::MAX, |m| m.saturating_sub(count_words(&overview)));
        let mut kept = 0;
        let ideas: Vec<Idea> = draft
            .ideas
            .iter()
            .map(|i| Idea {
                idea: tidy(&i.idea),
                detail: tidy(&i.detail),
            })
            .filter(|i| !i.idea.is_empty())
            .take(10)
            // The most important idea always stays. The rest must fit the learner's limit.
            .take_while(|i| {
                let words = count_words(&i.idea) + count_words(&i.detail);
                let fits = kept == 0 || words <= left;
                left = left.saturating_sub(words);
                kept += 1;
                fits
            })
            .collect();
        if overview.is_empty() || ideas.is_empty() {
            return Err(Problem::Other("The summary came back empty.".into()).into());
        }
        Ok(Summary {
            title: title.to_string(),
            author: author.map(str::to_string),
            overview,
            ideas,
            made_from,
            level: self.level,
        })
    }
}

fn schema(from_memory: bool) -> Value {
    let mut schema = json!({
        "type": "object",
        "properties": {
            "overview": {"type": "string"},
            "ideas": {
                "type": "array",
                "items": {
                    "type": "object",
                    "properties": {
                        "idea": {"type": "string"},
                        "detail": {"type": "string"}
                    },
                    "required": ["idea", "detail"]
                }
            }
        },
        "required": ["overview", "ideas"]
    });
    if from_memory {
        schema["properties"]["known"] = json!({"type": "boolean", "description": "Whether you know this very book well, from start to end"});
        schema["required"] = json!(["known", "overview", "ideas"]);
    }
    schema
}

/// Cuts a book into even parts of at most `max` letters, between paragraphs where it can.
/// Nothing is left out.
pub fn split(text: &str, max: usize) -> Vec<&str> {
    let total = text.chars().count();
    let count = total.div_ceil(max).max(1);
    // A little under the limit on average, so moving a cut to a paragraph stays inside it.
    let size = if count == 1 {
        total
    } else {
        total.div_ceil(count).min(max * 9 / 10)
    };
    let mut parts = Vec::new();
    let mut rest = text;
    while let Some((limit, _)) = rest.char_indices().nth(size) {
        let window = &rest[..limit];
        // Only look near the end, or a part could come out tiny.
        let mut near = limit - limit / 10;
        while !window.is_char_boundary(near) {
            near -= 1;
        }
        let cut = ["\r\n\r\n", "\n\n", "\n", " "]
            .iter()
            .find_map(|gap| window[near..].rfind(gap).map(|i| near + i + gap.len()))
            .unwrap_or(limit);
        parts.push(&rest[..cut]);
        rest = &rest[cut..];
    }
    if !rest.trim().is_empty() || parts.is_empty() {
        parts.push(rest);
    }
    parts
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn splitting_loses_nothing() {
        let book: String = (0..5000).map(|i| format!("Paragraph {i} é.\n\n")).collect();
        for max in [500, 9_999, 40_000, 1_000_000] {
            let parts = split(&book, max);
            assert_eq!(parts.concat(), book);
            assert!(parts.iter().all(|p| p.chars().count() <= max));
            assert!(
                parts.iter().all(|p| p.ends_with("\n\n")),
                "cut inside a paragraph"
            );
        }
        assert_eq!(split(&book, 1_000_000).len(), 1);
    }

    #[test]
    fn splits_text_with_no_gaps_at_all() {
        let wall = "語".repeat(2500);
        let parts = split(&wall, 1000);
        assert_eq!(parts.concat(), wall);
        assert!(parts.iter().all(|p| p.chars().count() <= 1000));
    }
}
