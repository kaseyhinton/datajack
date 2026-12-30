//! What the learner adds to an open topic or book: notes and follow-up questions. And keeping
//! it all, so it can be opened again another day.

use std::time::{Duration, Instant};

use super::app::{Act, App, Done, Goal, Screen, Section, Slot};
use super::books::LibraryState;
use super::input::TextInput;
use super::motion::Kind;
use crate::claude::Problem;
use crate::history::{self, History, Review, Session, Work};
use crate::teach::{Bank, Exchange, Game, Subject};

/// The learner's side of the topic or book on a screen.
pub struct Side {
    /// The saved session it belongs to, once there is one.
    pub(super) id: Option<String>,
    /// Whether the learner opened it from the list of saved ones.
    pub(super) from_list: bool,
    pub notes: TextInput,
    pub chat: Vec<Exchange>,
    pub question: TextInput,
    /// The question Claude is answering now.
    pub asked: String,
    pub problem: Option<Problem>,
    /// The sections that are folded away.
    folded: Vec<Section>,
    /// The short summary, if the learner asked for one, and whether it is on show.
    pub recap: Vec<String>,
    short: bool,
    /// When it was compacted, and the review games played.
    compacted: u64,
    pub reviews: Vec<Review>,
    /// What was prepared for the games.
    pub(super) bank: Bank,
    /// Whether the last work Claude was given here is a short summary, not a question.
    pub(super) compacting: bool,
    /// When something last changed that is not saved yet.
    changed: Option<Instant>,
}

impl Default for Side {
    fn default() -> Self {
        Side {
            id: None,
            from_list: false,
            notes: TextInput::many_lines(),
            chat: Vec::new(),
            question: TextInput::default(),
            asked: String::new(),
            problem: None,
            // Closed at first, to keep the screen calm.
            folded: vec![Section::Sources, Section::Notes],
            recap: Vec::new(),
            short: false,
            compacted: 0,
            reviews: Vec::new(),
            bank: Bank::default(),
            compacting: false,
            changed: None,
        }
    }
}

impl Side {
    /// Something was added that the short summary does not have.
    pub(super) fn outdate(&mut self) {
        self.recap.clear();
        self.bank = Bank::default();
        self.short = false;
    }

    /// Puts only the short summary on show, with the notes if there are any.
    fn shorten(&mut self) {
        self.short = true;
        self.folded
            .retain(|s| !matches!(s, Section::Main | Section::Notes));
        if self.notes.is_blank() {
            self.folded.push(Section::Notes);
        }
    }
}

/// How long the learner must pause before notes are saved.
const PAUSE: Duration = Duration::from_secs(1);

/// The screens that hold a session.
const HOLDERS: [Screen; 2] = [Screen::Learn, Screen::Books];

impl App {
    pub fn side(&self, screen: Screen) -> &Side {
        match screen {
            Screen::Books => &self.book_side,
            _ => &self.topic_side,
        }
    }

    pub(super) fn side_mut(&mut self, screen: Screen) -> &mut Side {
        match screen {
            Screen::Books => &mut self.book_side,
            _ => &mut self.topic_side,
        }
    }

    /// Whether Claude is answering a follow-up question on this screen.
    pub fn is_following_up(&self, screen: Screen) -> bool {
        self.job(Slot::FollowUp(screen)).is_some()
    }

    /// Whether a topic or a book is open here, to ask about and write notes on.
    pub fn has_session(&self, screen: Screen) -> bool {
        self.waiting_on(screen).is_none()
            && match screen {
                Screen::Learn => self.explanation().is_some(),
                Screen::Books => self.books.summary.is_some(),
                _ => false,
            }
    }

    pub(super) fn side_actions(&self, screen: Screen, acts: &mut Vec<Act>) {
        if !self.has_session(screen) {
            return;
        }
        if self.is_short(screen) {
            acts.push(Act::Fold(Section::Main));
            acts.extend(Game::ALL.map(Act::Play));
            acts.extend([Act::Source, Act::Compact]);
            self.note_actions(screen, acts);
            return;
        }
        let chat = &self.side(screen).chat;
        for (i, exchange) in chat.iter().enumerate() {
            let section = Section::FollowUp(i);
            acts.push(Act::Fold(section));
            if !self.is_folded(screen, section) {
                let first = self.first_page(screen, i);
                let count = exchange.research.pages().len();
                acts.extend((first..first + count).map(Act::Page));
            }
        }
        acts.push(Act::FollowUp);
        acts.push(match self.is_following_up(screen) {
            true => Act::StopAsking,
            false => Act::Ask,
        });
        self.note_actions(screen, acts);
        if !self.is_following_up(screen) {
            acts.push(Act::Compact);
        }
    }

    fn note_actions(&self, screen: Screen, acts: &mut Vec<Act>) {
        acts.push(Act::Fold(Section::Notes));
        if !self.is_folded(screen, Section::Notes) {
            acts.push(Act::Notes);
        }
    }

    /// The web pages a topic or a book was made from.
    pub(super) fn source_actions(&self, screen: Screen, acts: &mut Vec<Act>) {
        let count = self.first_page(screen, 0);
        if count > 0 {
            acts.push(Act::Fold(Section::Sources));
            if !self.is_folded(screen, Section::Sources) {
                acts.extend((0..count).map(Act::Page));
            }
        }
    }

    /// The place of a follow-up answer's first web page among all the pages on a screen.
    pub(super) fn first_page(&self, screen: Screen, answer: usize) -> usize {
        let chat = &self.side(screen).chat;
        let later = chat[answer..].iter().map(|x| x.research.pages().len());
        self.pages(screen).len() - later.sum::<usize>()
    }

    // ---- Folding ----

    pub fn is_folded(&self, screen: Screen, section: Section) -> bool {
        self.side(screen).folded.contains(&section)
    }

    pub(super) fn unfold(&mut self, screen: Screen, section: Section) {
        self.side_mut(screen).folded.retain(|s| *s != section);
    }

    pub(super) fn fold_or_open(&mut self, section: Section) {
        let screen = self.screen;
        if !self.is_folded(screen, section) {
            self.side_mut(screen).folded.push(section);
        } else {
            self.unfold(screen, section);
            if section == Section::Notes {
                self.set_focus(Act::Notes);
                return;
            }
        }
        self.set_focus(Act::Fold(section));
    }

    /// The section the learner is in: the one with the focus, or if that is out of sight, the one
    /// in the middle of the window.
    pub fn section_here(&self) -> Option<Section> {
        let acts = self.actions();
        let focus = self.focus_on_page();
        let spots = &self.view.spots;
        let seen = self.scroll..self.scroll + self.view.height;
        let away = spots
            .iter()
            .find(|t| t.act == focus)
            .is_some_and(|t| !seen.contains(&t.line()));
        let in_sight = || {
            let heads = spots.iter().filter_map(|t| match t.act {
                Act::Fold(section) => Some((section, t.line())),
                _ => None,
            });
            let middle = self.scroll + self.view.height / 2;
            let above = heads.clone().rfind(|(_, line)| *line <= middle);
            above.or(heads.clone().next()).map(|(section, _)| section)
        };
        let section = match away {
            true => in_sight(),
            false => None,
        };
        let section = section.unwrap_or_else(|| self.section_of(focus));
        acts.contains(&Act::Fold(section)).then_some(section)
    }

    /// The section that something to press belongs to.
    fn section_of(&self, act: Act) -> Section {
        let screen = self.screen;
        let chat = self.side(screen).chat.len();
        match act {
            Act::Fold(section) => section,
            Act::Notes => Section::Notes,
            // The question box goes with the newest answer.
            Act::FollowUp | Act::Ask if chat > 0 => Section::FollowUp(chat - 1),
            Act::Page(i) => match (0..chat).rfind(|n| self.first_page(screen, *n) <= i) {
                Some(n) => Section::FollowUp(n),
                None => Section::Sources,
            },
            _ => Section::Main,
        }
    }

    /// Where the focus goes when the learner leaves a box: the section it belongs to.
    pub(super) fn focus_beside(&self, input: Act) -> Act {
        match self.section_of(input) {
            Section::Main => self.rest_focus(self.screen),
            section => Act::Fold(section),
        }
    }

    /// Where the focus rests on an open topic or book.
    fn rest_focus(&self, screen: Screen) -> Act {
        match screen {
            Screen::Learn => self.reading_focus(),
            _ if self.is_short(screen) => self.short_focus(screen),
            _ => Act::Fold(Section::Main),
        }
    }

    // ---- The short summary ----

    /// Where the focus rests on a short summary: on the first game when it is time to play.
    pub(super) fn short_focus(&self, screen: Screen) -> Act {
        match self.is_due(screen) {
            true => Act::Play(Game::ALL[0]),
            false => Act::Compact,
        }
    }

    /// When the open topic or book is best reviewed.
    pub fn next_review(&self, screen: Screen) -> u64 {
        let side = self.side(screen);
        history::next_review(side.compacted, &side.reviews)
    }

    /// Whether it is time for that.
    pub fn is_due(&self, screen: Screen) -> bool {
        !self.side(screen).recap.is_empty() && self.next_review(screen) <= history::now()
    }

    /// The name of the open topic or book.
    pub fn title_on(&self, screen: Screen) -> String {
        let title = match screen {
            Screen::Books => self.books.summary.as_ref().map(|s| &s.title),
            _ => self.explanation().map(|e| &e.title),
        };
        title.cloned().unwrap_or_default()
    }

    /// Puts the short summary of a session from the list on show. When it is time to review it,
    /// its points stay folded, so the learner can try to remember them first.
    fn shorten_for_review(&mut self, screen: Screen) {
        let due = self.is_due(screen);
        let side = self.side_mut(screen);
        side.shorten();
        if due {
            side.folded.push(Section::Main);
        }
    }

    /// Whether only the short summary is on show.
    pub fn is_short(&self, screen: Screen) -> bool {
        let side = self.side(screen);
        side.short && !side.recap.is_empty()
    }

    /// Shows everything, or the short summary. Claude writes that if there is none yet.
    pub(super) fn compact(&mut self) {
        let screen = self.screen;
        if self.is_short(screen) {
            let side = self.side_mut(screen);
            side.short = false;
            side.folded
                .retain(|s| !matches!(s, Section::Main | Section::Notes));
            self.point(screen, self.rest_focus(screen), Goal::Anchor);
            return;
        }
        if !self.side(screen).recap.is_empty() {
            self.side_mut(screen).shorten();
            self.point(screen, Act::Compact, Goal::Anchor);
            return;
        }
        let Some(subject) = self.subject(screen) else {
            return;
        };
        let side = self.side_mut(screen);
        side.compacting = true;
        side.asked = "Short summary".into();
        side.problem = None;
        let chat = side.chat.clone();
        let tutor = self.tutor.clone();
        self.start(Slot::FollowUp(screen), move |cancel, on| {
            Done::Compacted(screen, tutor.compact(&subject, &chat, cancel, on))
        });
        self.doing(Slot::FollowUp(screen), "Boiling it down");
        self.set_focus(Act::StopAsking);
    }

    pub(super) fn compacted(&mut self, screen: Screen, result: Result<Vec<String>, Problem>) {
        let waited = self.focus_on(screen) == Some(Act::StopAsking);
        match result {
            Ok(points) => {
                let side = self.side_mut(screen);
                side.recap = points;
                side.compacted = history::now();
                self.drop_game(screen);
                self.keep(screen);
                self.prepare(screen);
                if waited {
                    self.side_mut(screen).shorten();
                    self.point(screen, Act::Compact, Goal::Anchor);
                    self.animate(screen, Kind::Decode);
                } else {
                    self.notice = Some("The short summary is ready. Press m to see it.".into());
                }
            }
            Err(problem) => {
                if waited {
                    self.point(screen, Act::Compact, Goal::Focus);
                }
                if !self.needs_setup(&problem) {
                    self.side_mut(screen).problem = Some(problem);
                }
            }
        }
    }

    // ---- Follow-up questions ----

    /// What the learner has read on a screen, for Claude.
    pub(super) fn subject(&self, screen: Screen) -> Option<Subject> {
        match screen {
            Screen::Books => self.books.summary.as_ref().map(Subject::from),
            _ => self.explanation().map(Subject::from),
        }
    }

    pub(super) fn ask_follow_up(&mut self) {
        let screen = self.screen;
        if self.is_following_up(screen) {
            return;
        }
        let subject = self.subject(screen);
        let side = self.side_mut(screen);
        let (Some(subject), false) = (subject, side.question.is_blank()) else {
            self.set_focus(Act::FollowUp);
            return;
        };
        let question = side.question.text().trim().to_string();
        side.question.clear();
        side.asked = question.clone();
        side.compacting = false;
        side.problem = None;
        // Everything read so far makes room for the answer. Notes and the choice about sources
        // stay as they are.
        side.folded
            .retain(|s| matches!(s, Section::Notes | Section::Sources));
        side.folded.push(Section::Main);
        side.folded
            .extend((0..side.chat.len()).map(Section::FollowUp));
        let before = side.chat.clone();
        let tutor = self.tutor.clone();
        self.start(Slot::FollowUp(screen), move |cancel, on| {
            Done::FollowUp(
                screen,
                tutor.answer(&subject, &before, &question, cancel, on),
            )
        });
        self.doing(Slot::FollowUp(screen), "Thinking about your question");
        self.set_focus(Act::StopAsking);
    }

    pub(super) fn stop_asking(&mut self) {
        let screen = self.screen;
        self.stop_job(Slot::FollowUp(screen));
        if self.side(screen).compacting {
            self.set_focus(Act::Compact);
            return;
        }
        self.give_question_back(screen);
        self.set_focus(Act::FollowUp);
    }

    /// Puts an unanswered question back in the box, unless the learner is typing another.
    fn give_question_back(&mut self, screen: Screen) {
        let side = self.side_mut(screen);
        if side.question.is_blank() {
            side.question.set(&side.asked.clone());
        }
    }

    pub(super) fn followed_up(&mut self, screen: Screen, result: Result<Exchange, Problem>) {
        // A learner who moved on to something else is left in peace.
        let waited = self.focus_on(screen) == Some(Act::StopAsking);
        match result {
            Ok(exchange) => {
                let side = self.side_mut(screen);
                side.chat.push(exchange);
                side.outdate();
                self.drop_game(screen);
                self.keep(screen);
                if waited {
                    self.point(screen, Act::FollowUp, Goal::Latest);
                } else {
                    self.notice = Some("Your follow-up question has been answered.".into());
                }
            }
            Err(problem) => {
                self.give_question_back(screen);
                if waited {
                    self.point(screen, Act::FollowUp, Goal::Focus);
                }
                if !self.needs_setup(&problem) {
                    self.side_mut(screen).problem = Some(problem);
                }
            }
        }
    }

    // ---- Keeping it ----

    /// What there is to keep on a screen.
    fn work_on(&self, screen: Screen) -> Option<Work> {
        match screen {
            Screen::Learn => self.explanation().map(|e| Work::Topic {
                asked: self.asked.clone(),
                versions: self.versions.clone(),
                shown: e.level,
                step: self.practice.step,
            }),
            Screen::Books => self.books.summary.clone().map(|summary| Work::Book {
                summary,
                source: self.books.chosen.clone(),
            }),
            _ => None,
        }
    }

    /// Saves the session on a screen now.
    pub(super) fn keep(&mut self, screen: Screen) {
        let Some(work) = self.work_on(screen) else {
            return;
        };
        let side = self.side_mut(screen);
        side.changed = None;
        let session = Session {
            id: side.id.get_or_insert_with(History::new_id).clone(),
            used: history::now(),
            work,
            notes: side.notes.text(),
            chat: side.chat.clone(),
            recap: side.recap.clone(),
            compacted: side.compacted,
            reviews: side.reviews.clone(),
            bank: side.bank.clone(),
        };
        if self.history.save(&session).is_err() {
            self.notice = Some("This session could not be saved on this computer.".into());
        }
    }

    /// Remembers to save the session on a screen, once the learner pauses.
    pub(super) fn touch(&mut self, screen: Screen) {
        self.side_mut(screen).changed = Some(Instant::now());
    }

    /// Saves whatever is not saved yet.
    pub(super) fn keep_all(&mut self) {
        for screen in HOLDERS {
            if self.side(screen).changed.is_some() {
                self.keep(screen);
            }
        }
    }

    /// Saves what has lain still for a moment. Returns whether there was anything.
    pub(super) fn keep_settled(&mut self) -> bool {
        let mut any = false;
        for screen in HOLDERS {
            let since = self.side(screen).changed;
            if since.is_some_and(|at| at.elapsed() >= PAUSE) {
                self.keep(screen);
                any = true;
            }
        }
        any
    }

    /// Puts the session on a screen away, to make room for another.
    pub(super) fn put_away(&mut self, screen: Screen) {
        if self.side(screen).changed.is_some() {
            self.keep(screen);
        }
        self.stop_job(Slot::FollowUp(screen));
        self.drop_game(screen);
        *self.side_mut(screen) = Side::default();
    }

    // ---- Opening it again ----

    pub(super) fn open_past(&mut self, at: usize) {
        let Some(session) = self.past.get(at).cloned() else {
            return;
        };
        let screen = match &session.work {
            Work::Topic { .. } => Screen::Learn,
            Work::Book { .. } => Screen::Books,
        };
        // What is on the screen already may be newer than what was saved.
        if self.side(screen).id.as_ref() == Some(&session.id) && self.has_session(screen) {
            let side = self.side_mut(screen);
            side.from_list = true;
            if !side.recap.is_empty() && (!side.short || self.is_due(screen)) {
                self.shorten_for_review(screen);
                self.point(screen, self.short_focus(screen), Goal::Anchor);
            }
            self.go(screen);
            return;
        }
        self.put_away(screen);
        self.stop_job(screen);
        let compacted = session.compacted_at();
        match session.work {
            Work::Topic {
                asked,
                versions,
                shown,
                step,
            } => {
                self.reset_practice();
                self.problem = None;
                (self.asked, self.asked_level) = (asked, shown);
                (self.versions, self.shown) = (versions, shown);
                let last = self.explanation().map_or(0, |e| e.steps.len() - 1);
                self.practice.step = step.min(last);
                self.topic.clear();
            }
            Work::Book { summary, source } => {
                let b = &mut self.books;
                b.title.set(&summary.title);
                b.author.set(summary.author.as_deref().unwrap_or(""));
                b.asked = summary.title.clone();
                b.matches.clear();
                b.trouble = None;
                b.library = LibraryState::Fine;
                b.chosen = source;
                b.summary = Some(summary);
            }
        }
        let side = self.side_mut(screen);
        side.compacted = compacted;
        side.reviews = session.reviews;
        side.bank = session.bank;
        side.id = Some(session.id);
        side.notes.set(&session.notes);
        side.chat = session.chat;
        side.folded = (0..side.chat.len()).map(Section::FollowUp).collect();
        side.folded.push(Section::Sources);
        if side.notes.is_blank() {
            side.folded.push(Section::Notes);
        }
        side.from_list = true;
        side.recap = session.recap;
        // Whoever compacted it comes back for a quick review.
        if !side.recap.is_empty() {
            self.shorten_for_review(screen);
            self.prepare(screen);
        }
        self.go(screen);
        self.point(screen, self.rest_focus(screen), Goal::Anchor);
    }

    /// Removes a past session. It takes two presses, because it cannot be undone.
    pub(super) fn forget_past(&mut self, at: usize) {
        let Some((id, title)) = self.past.get(at).map(|s| (s.id.clone(), s.title())) else {
            return;
        };
        if self.forgetting.take().as_ref() != Some(&id) {
            self.notice = Some(format!(
                "Press Delete again to remove \"{title}\" for good."
            ));
            self.forgetting = Some(id);
            return;
        }
        if self.history.remove(&id).is_err() {
            self.notice = Some("It could not be removed.".into());
            return;
        }
        self.past.remove(at);
        for screen in HOLDERS {
            let side = self.side_mut(screen);
            if side.id.as_ref() == Some(&id) {
                (side.id, side.changed) = (None, None);
            }
        }
        self.notice = Some("Removed.".into());
        let next = at.min(self.past.len().saturating_sub(1));
        self.set_focus(match self.past.is_empty() {
            true => Act::Menu,
            false => Act::Past(next),
        });
    }
}
