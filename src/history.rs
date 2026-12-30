//! Topics and books the learner opened before, with their notes and follow-up questions.
//!
//! Each session is one small file on this computer.

use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use crate::books::{Match, Summary};
use crate::teach::{Bank, Exchange, Explanation, Game, Level};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Session {
    /// The name of its file, without the ending.
    #[serde(skip)]
    pub id: String,
    /// When it was last used, in seconds since 1970.
    pub used: u64,
    pub work: Work,
    #[serde(default)]
    pub notes: String,
    #[serde(default)]
    pub chat: Vec<Exchange>,
    /// The short points it was compacted to, if the learner asked for that. The rest is kept.
    #[serde(default)]
    pub recap: Vec<String>,
    /// When it was compacted, in seconds since 1970.
    #[serde(default)]
    pub compacted: u64,
    /// The review games played, the first one first.
    #[serde(default)]
    pub reviews: Vec<Review>,
    /// What was prepared for the games.
    #[serde(default)]
    pub bank: Bank,
}

/// A review game that was finished.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Review {
    pub game: Game,
    pub at: u64,
    /// From 0 to 100.
    pub score: u8,
}

/// The least score that counts as remembered.
pub const PASS: u8 = 60;

const DAY: u64 = 86_400;
/// Days to wait after compacting, and then after each review that went well.
const WAITS: [u64; 5] = [1, 3, 7, 21, 60];

/// When something is best reviewed next. Every good review makes the wait longer, and a bad one
/// starts again. Playing early does no harm and no good.
pub fn next_review(compacted: u64, reviews: &[Review]) -> u64 {
    // A third of a day early, so what was read in the evening is ready the next morning.
    let after = |at: u64, stage: usize| at + WAITS[stage] * DAY - DAY / 3;
    let mut stage = 0;
    let mut due = after(compacted, stage);
    for review in reviews.iter().filter(|r| r.at >= compacted) {
        if review.score < PASS {
            stage = 0;
            due = after(review.at, stage);
        } else if review.at >= due {
            stage = (stage + 1).min(WAITS.len() - 1);
            due = after(review.at, stage);
        }
    }
    due
}

/// How long until then, in words.
pub fn wait_until(due: u64, now: u64) -> String {
    let hours = due.saturating_sub(now).div_ceil(3600);
    match hours {
        0 => "now".into(),
        1 => "in 1 hour".into(),
        2..36 => format!("in {hours} hours"),
        _ => format!("in {} days", (hours + 12) / 24),
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Work {
    Topic {
        /// What the learner typed.
        asked: String,
        versions: Vec<Explanation>,
        /// The level of the version that was on show, and its open step, counted from 0.
        shown: Level,
        #[serde(default)]
        step: usize,
    },
    Book {
        summary: Summary,
        /// The book in Project Gutenberg, if it came from there.
        #[serde(default)]
        source: Option<Match>,
    },
}

impl Session {
    pub fn title(&self) -> &str {
        match &self.work {
            Work::Topic { asked, shown, .. } => {
                self.version(*shown).map_or(asked, |e| e.title.as_str())
            }
            Work::Book { summary, .. } => &summary.title,
        }
    }

    /// When it was compacted. Files from before that was written down only say when they were
    /// last used.
    pub fn compacted_at(&self) -> u64 {
        match self.compacted {
            0 => self.used,
            at => at,
        }
    }

    /// Whether it is time to review it.
    pub fn is_due(&self, now: u64) -> bool {
        !self.recap.is_empty() && next_review(self.compacted_at(), &self.reviews) <= now
    }

    fn version(&self, level: Level) -> Option<&Explanation> {
        match &self.work {
            Work::Topic { versions, .. } => versions.iter().find(|e| e.level == level),
            Work::Book { .. } => None,
        }
    }

    /// Whether there is something to open. A file changed by hand may hold nothing.
    fn is_whole(&self) -> bool {
        match &self.work {
            Work::Topic { shown, .. } => self.version(*shown).is_some_and(|e| !e.steps.is_empty()),
            Work::Book { .. } => true,
        }
    }

    /// One line about it: what it is, what the learner added, and when.
    pub fn about(&self, now: u64) -> String {
        let mut parts = vec![match &self.work {
            Work::Topic { shown, .. } => format!("Topic, level {}", shown.number()),
            Work::Book { summary, .. } => match &summary.author {
                Some(author) => format!("Book by {author}"),
                None => "Book".into(),
            },
        }];
        match self.chat.len() {
            0 => {}
            1 => parts.push("1 follow-up".into()),
            n => parts.push(format!("{n} follow-ups")),
        }
        if !self.recap.is_empty() {
            parts.push("compacted".into());
            if self.is_due(now) {
                parts.push("due for review".into());
            }
        }
        if !self.notes.trim().is_empty() {
            parts.push("with notes".into());
        }
        parts.push(ago(now.saturating_sub(self.used)));
        parts.join(", ")
    }
}

/// Seconds since 1970.
pub fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

fn ago(seconds: u64) -> String {
    let (n, unit) = match seconds {
        0..60 => return "just now".into(),
        60..3600 => (seconds / 60, "minute"),
        3600..86_400 => (seconds / 3600, "hour"),
        _ => (seconds / 86_400, "day"),
    };
    format!("{n} {unit}{} ago", if n == 1 { "" } else { "s" })
}

/// The folder the sessions live in.
#[derive(Debug, Clone)]
pub struct History {
    dir: PathBuf,
}

impl History {
    pub fn new(dir: impl Into<PathBuf>) -> Self {
        History { dir: dir.into() }
    }

    /// A name no other session has.
    pub fn new_id() -> String {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let time = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_millis());
        let n = NEXT.fetch_add(1, Ordering::Relaxed);
        // The process keeps two windows of DataJack from picking the same name.
        format!("{time}-{}-{n}", std::process::id())
    }

    fn file(&self, id: &str) -> PathBuf {
        self.dir.join(format!("{id}.json"))
    }

    /// Saves a session. A crash part way leaves the old file whole.
    pub fn save(&self, session: &Session) -> io::Result<()> {
        std::fs::create_dir_all(&self.dir)?;
        let file = self.file(&session.id);
        let part = file.with_extension("part");
        std::fs::write(&part, serde_json::to_vec_pretty(session)?)?;
        std::fs::rename(part, file)
    }

    /// Every session that can be read, the last used one first.
    pub fn list(&self) -> Vec<Session> {
        let mut sessions: Vec<Session> = std::fs::read_dir(&self.dir)
            .into_iter()
            .flatten()
            .flatten()
            .filter_map(|entry| read(&entry.path()))
            .collect();
        sessions.sort_by(|a, b| (b.used, &b.id).cmp(&(a.used, &a.id)));
        sessions
    }

    pub fn load(&self, id: &str) -> Option<Session> {
        read(&self.file(id))
    }

    pub fn remove(&self, id: &str) -> io::Result<()> {
        std::fs::remove_file(self.file(id))
    }
}

fn read(path: &Path) -> Option<Session> {
    if path.extension()? != "json" {
        return None;
    }
    let mut session: Session = serde_json::from_slice(&std::fs::read(path).ok()?).ok()?;
    session.id = path.file_stem()?.to_str()?.to_string();
    session.bank.mend();
    session.is_whole().then_some(session)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::books::{Idea, MadeFrom};
    use crate::teach::{Research, Step};

    fn topic(used: u64) -> Session {
        Session {
            id: History::new_id(),
            used,
            work: Work::Topic {
                asked: "jaz".into(),
                versions: vec![Explanation {
                    level: Level::Moderate,
                    title: "Jazz".into(),
                    meaning: None,
                    steps: vec![Step {
                        title: "One".into(),
                        text: "Text, “quoted” 日本.".into(),
                    }],
                    has_example: false,
                    research: Research::NoWeb,
                }],
                shown: Level::Moderate,
                step: 0,
            },
            notes: "line one\nline two".into(),
            chat: Vec::new(),
            recap: vec!["Short.".into()],
            compacted: 0,
            reviews: Vec::new(),
            bank: Bank::default(),
        }
    }

    fn book(used: u64) -> Session {
        Session {
            id: History::new_id(),
            used,
            work: Work::Book {
                summary: Summary {
                    title: "Emma".into(),
                    author: Some("Jane Austen".into()),
                    overview: "Overview.".into(),
                    ideas: vec![Idea {
                        idea: "A".into(),
                        detail: "B".into(),
                    }],
                    made_from: MadeFrom::Memory,
                    level: Level::Moderate,
                },
                source: None,
            },
            notes: String::new(),
            chat: Vec::new(),
            recap: Vec::new(),
            compacted: 0,
            reviews: Vec::new(),
            bank: Bank::default(),
        }
    }

    #[test]
    fn sessions_come_back_whole_and_bad_files_do_no_harm() {
        let dir = std::env::temp_dir().join(format!("datajack-history-{}", std::process::id()));
        let history = History::new(&dir);
        assert!(history.list().is_empty(), "no folder yet");
        let (old, new) = (topic(100), book(200));
        history.save(&old).unwrap();
        history.save(&new).unwrap();
        for (name, text) in [
            ("a.json", "{"),
            ("b.json", "{}"),
            ("c.txt", "hello"),
            (
                "d.json",
                r#"{"used":1,"work":{"Topic":{"asked":"x","versions":[],"shown":"One"}}}"#,
            ),
        ] {
            std::fs::write(dir.join(name), text).unwrap();
        }
        assert_eq!(history.list(), [new.clone(), old.clone()]);
        history.remove(&new.id).unwrap();
        assert_eq!(history.list(), [old]);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_session_is_described_in_one_line() {
        assert_eq!(topic(0).title(), "Jazz");
        assert_eq!(
            topic(0).about(30),
            "Topic, level 2, compacted, with notes, just now"
        );
        assert_eq!(book(0).about(7200), "Book by Jane Austen, 2 hours ago");
        assert_eq!(ago(86_400), "1 day ago");
        assert_eq!(
            topic(0).about(DAY),
            "Topic, level 2, compacted, due for review, with notes, 1 day ago"
        );
    }

    #[test]
    fn good_reviews_make_the_wait_longer_and_bad_ones_start_again() {
        let review = |day: u64, score| Review {
            game: Game::Blackout,
            at: day * DAY,
            score,
        };
        let days = |reviews: &[Review]| (next_review(DAY, reviews) + DAY / 3) / DAY;
        assert_eq!(days(&[]), 2);
        assert_eq!(days(&[review(2, 80)]), 5);
        assert_eq!(days(&[review(2, 80), review(5, PASS)]), 12);
        assert_eq!(
            days(&[review(2, 80), review(3, 90)]),
            5,
            "early changes nothing"
        );
        assert_eq!(days(&[review(2, 80), review(5, 20)]), 6);
        assert_eq!(
            days(&[review(0, 90)]),
            2,
            "from before it was compacted again"
        );
        let many: Vec<Review> = (1..200).map(|n| review(n * 70, 100)).collect();
        assert_eq!(days(&many), 199 * 70 + 60, "never longer than two months");
    }

    #[test]
    fn scores_from_when_the_games_had_other_names_still_count() {
        for (old, game) in [
            ("CorruptedFile", Game::DeadSector),
            ("CoreDump", Game::Blackout),
            ("BlackIce", Game::Firewall),
        ] {
            let review = format!(r#"{{"game":"{old}","at":5,"score":70}}"#);
            let review: Review = serde_json::from_str(&review).unwrap();
            assert_eq!(review.game, game);
        }
    }

    #[test]
    fn a_wait_is_told_in_hours_and_then_days() {
        for (seconds, said) in [
            (0, "now"),
            (60, "in 1 hour"),
            (16 * 3600, "in 16 hours"),
            (3 * DAY - DAY / 3, "in 3 days"),
            (7 * DAY, "in 7 days"),
        ] {
            assert_eq!(wait_until(1000 + seconds, 1000), said);
        }
        assert_eq!(wait_until(5, 1000), "now");
    }
}
