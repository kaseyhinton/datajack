//! What the app knows, and what happens when the learner does something.

use std::collections::HashMap;
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver, Sender};
use std::time::{Duration, Instant};

use ratatui::buffer::Buffer;
use ratatui::crossterm::event::{Event, KeyCode, KeyEvent, KeyEventKind, KeyModifiers};

use super::books::{Books, ReadyText, Shelf};
use super::input::TextInput;
use super::motion::{Effect, Kind, Motion};
use super::opening::Opening;
use super::practice::Practice;
use super::theme::{Colors, Theme};
use crate::books::{BookFile, FileProblem};
use crate::claude::{Cancel, Claude, Problem, Progress, Status, WebPage};
use crate::settings::{Settings, Store};
use crate::teach::{Check, Example, Explainer, Explanation, Level, Question};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Screen {
    /// How to get Claude ready.
    Setup,
    Learn,
    Books,
    /// Choosing a book file from this computer.
    AddFile,
    /// Choosing a level.
    Levels,
    /// Quick questions about the open topic.
    Quiz,
    /// A worked example for the open topic.
    Example,
}

impl Screen {
    /// The screen in the menu that this one belongs to.
    pub fn home(self) -> Screen {
        match self {
            Screen::Quiz | Screen::Example => Screen::Learn,
            Screen::AddFile => Screen::Books,
            other => other,
        }
    }
}

/// The main menu: key, full name, short name, screen.
pub const MENU: [(u8, &str, &str, Screen); 3] = [
    (1, "Learn", "Learn", Screen::Learn),
    (2, "Books", "Books", Screen::Books),
    (3, "My level", "Level", Screen::Levels),
];

/// Turns animation up and down.
pub const MOTION_KEY: u8 = 4;

/// Everything a learner can move to or press.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Act {
    /// The box for a topic.
    Topic,
    Explain,
    Stop,
    Retry,
    CheckAgain,
    Deeper,
    Simpler,
    /// Choose this level.
    Pick(Level),
    /// Open the page with this place in the list of pages used.
    Page(usize),
    /// The boxes for a book.
    BookTitle,
    BookAuthor,
    GetSummary,
    /// Go and choose a file.
    OwnFile,
    /// Take the book with this place in the list of matches.
    Book(usize),
    /// Sum the chosen book up from memory.
    QuickSummary,
    /// Have Claude read all of the chosen book.
    FullRead,
    /// Back to the list of matches.
    OtherBook,
    /// Not one of these: look on the web.
    LookOnWeb,
    /// The box for a file's place on this computer.
    FilePath,
    SumUpFile,
    Cancel,
    /// Open this folder, or take this file.
    Entry(usize),
    /// One step back or on, in an explanation or a worked example.
    Back,
    Next,
    /// Between one step at a time and the whole explanation.
    ReadMode,
    Questions,
    Example,
    /// The box for an answer.
    Answer,
    CheckAnswer,
    DontKnow,
    NextQuestion,
    /// Open the step with this place again.
    ReadAgain(usize),
    /// The same questions once more.
    Again,
    Compare,
    LookBack,
    /// Back to the explanation.
    Leave,
}

impl Act {
    /// Whether this is a box to type in.
    pub fn is_input(self) -> bool {
        matches!(
            self,
            Act::Topic | Act::BookTitle | Act::BookAuthor | Act::FilePath | Act::Answer
        )
    }

    /// Whether this is one of a list, where the arrow keys move up and down.
    pub fn is_item(self) -> bool {
        matches!(
            self,
            Act::Pick(_)
                | Act::Page(_)
                | Act::Book(_)
                | Act::QuickSummary
                | Act::FullRead
                | Act::Entry(_)
                | Act::ReadAgain(_)
        )
    }
}

/// Work going on in the background.
pub struct Job {
    id: u64,
    /// The screen that shows the learner it is going on. None for work they need not know about.
    screen: Option<Screen>,
    pub cancel: Cancel,
    pub progress: Progress,
    pub started: Instant,
}

pub(super) enum Done {
    Checked(Status),
    Explained(Result<Explanation, Problem>),
    Questions(Result<Vec<Question>, Problem>),
    Answer(Result<Check, Problem>),
    Example(Result<Option<Example>, Problem>),
    Shelf(Shelf),
    FileRead(Result<BookFile, FileProblem>),
}

enum News {
    Progress(Progress),
    Done(Done),
}

/// What the last drawing looked like, so keys can scroll it.
#[derive(Default)]
pub struct View {
    pub height: usize,
    pub lines: usize,
}

/// Where to scroll at the next drawing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Goal {
    /// Stay put.
    Stay,
    /// Bring the focused action into sight.
    Focus,
    /// Show the start of new content.
    Anchor,
}

/// A spot on a screen to come back to.
#[derive(Clone, Copy)]
struct Place {
    focus: Act,
    scroll: usize,
    goal: Goal,
}

pub struct App {
    pub theme: Theme,
    pub screen: Screen,
    pub focus: Act,
    pub scroll: usize,
    pub goal: Goal,
    pub view: View,
    pub quit: bool,
    /// Something worth a line at the bottom of the screen, until the next action.
    pub notice: Option<String>,
    pub settings: Settings,
    store: Store,
    /// Where the learner was on the screens they left.
    left: HashMap<Screen, Place>,
    /// Work under way, at most one piece for each screen.
    jobs: Vec<Job>,
    /// Where to go once Claude is ready again.
    after_setup: Screen,

    pub topic: TextInput,
    /// The topic last asked for, and the level it was asked at.
    pub asked: String,
    pub asked_level: Level,
    /// Every version of the open topic so far, and the level of the one on show.
    versions: Vec<Explanation>,
    shown: Level,
    pub problem: Option<Problem>,
    pub books: Books,
    pub practice: Practice,
    /// What the last look for Claude found.
    pub status: Status,
    /// How many times the learner chose "Check again".
    pub checks: usize,

    /// The opening, while it plays.
    pub opening: Option<Opening>,
    pub effect: Option<Effect>,
    /// The last drawing, before any effect was laid over it.
    pub drawn: Option<Buffer>,
    /// When the app started, to time what never stops moving.
    pub born: Instant,

    /// Opens a web address.
    pub browser: fn(&str) -> std::io::Result<()>,
    claude: Claude,
    explainer: Explainer,
    next_job: u64,
    /// Held by every piece of background work until it has really ended.
    working: Arc<()>,
    tx: Sender<(u64, News)>,
    rx: Receiver<(u64, News)>,
}

impl App {
    pub fn new(claude: Claude, colors: Colors, store: Store) -> Self {
        let (tx, rx) = mpsc::channel();
        App {
            theme: Theme::new(colors),
            screen: Screen::Learn,
            focus: Act::Topic,
            scroll: 0,
            goal: Goal::Stay,
            view: View::default(),
            quit: false,
            notice: None,
            settings: store.load(),
            store,
            left: HashMap::new(),
            jobs: Vec::new(),
            after_setup: Screen::Learn,
            topic: TextInput::default(),
            asked: String::new(),
            asked_level: Level::One,
            versions: Vec::new(),
            shown: Level::One,
            problem: None,
            books: Books::new(claude.clone()),
            practice: Practice::new(claude.clone()),
            status: Status::Ready,
            checks: 0,
            opening: None,
            effect: None,
            drawn: None,
            born: Instant::now(),
            browser: crate::browser::open,
            explainer: Explainer::new(claude.clone()),
            claude,
            next_job: 0,
            working: Arc::new(()),
            tx,
            rx,
        }
    }

    /// The work the learner is waiting for on this screen.
    pub fn waiting(&self) -> Option<&Job> {
        self.waiting_on(self.screen)
    }

    pub(super) fn waiting_on(&self, screen: Screen) -> Option<&Job> {
        self.jobs.iter().find(|j| j.screen == Some(screen))
    }

    /// Whether the look for Claude is still going on.
    pub fn is_checking(&self) -> bool {
        self.jobs.iter().any(|j| j.screen.is_none())
    }

    /// Whether any work is under way.
    pub fn busy(&self) -> bool {
        !self.jobs.is_empty()
    }

    /// The explanation on show.
    pub fn explanation(&self) -> Option<&Explanation> {
        self.version(self.shown)
    }

    /// The level of the version on show, or of the one being written.
    pub fn level_in_use(&self) -> Level {
        match self.explanation() {
            _ if self.waiting_on(Screen::Learn).is_some() => self.asked_level,
            Some(e) => e.level,
            None => self.settings.level,
        }
    }

    fn version(&self, level: Level) -> Option<&Explanation> {
        self.versions.iter().find(|e| e.level == level)
    }

    // ---- What can be done right now ----

    /// Every action on offer, in the order Tab visits them.
    pub fn actions(&self) -> Vec<Act> {
        self.actions_on(self.screen)
    }

    pub(super) fn actions_on(&self, screen: Screen) -> Vec<Act> {
        let mut acts = Vec::new();
        match screen {
            Screen::Levels => acts.extend(Level::ALL.map(Act::Pick)),
            Screen::Setup => acts.push(Act::CheckAgain),
            Screen::Books => self.book_actions(&mut acts),
            Screen::AddFile => self.file_actions(&mut acts),
            Screen::Quiz => self.quiz_actions(&mut acts),
            Screen::Example => self.lesson_actions(&mut acts),
            Screen::Learn => {
                acts.extend([Act::Topic, Act::Explain]);
                if self.waiting_on(screen).is_some() {
                    acts.push(Act::Stop);
                } else {
                    if self.problem.is_some() {
                        acts.push(Act::Retry);
                    }
                    if let Some(e) = self.explanation() {
                        if e.level.simpler().is_some() {
                            acts.push(Act::Simpler);
                        }
                        if e.level.deeper().is_some() {
                            acts.push(Act::Deeper);
                        }
                        self.reading_actions(e, &mut acts);
                        acts.extend((0..e.research.pages().len()).map(Act::Page));
                    }
                }
            }
        }
        acts
    }

    /// The letter that presses an action, when no text box is in use.
    pub fn hotkey(&self, act: Act) -> Option<char> {
        match act {
            Act::Retry => Some('r'),
            Act::CheckAgain => Some('c'),
            Act::Topic | Act::BookTitle => Some('n'),
            Act::OwnFile => Some('f'),
            Act::Next | Act::NextQuestion => Some('→'),
            Act::Back => Some('←'),
            Act::ReadMode => Some('a'),
            Act::Example => Some('e'),
            Act::Questions => Some('q'),
            Act::Leave => Some('b'),
            Act::LookBack => Some('l'),
            Act::LookOnWeb => Some('w'),
            Act::SumUpFile => Some('u'),
            Act::Deeper => Some('d'),
            Act::Simpler => Some('s'),
            Act::Pick(level) => Some((b'0' + level.number()) as char),
            Act::Page(i @ 0..9) => Some((b'1' + i as u8) as char),
            _ => None,
        }
    }

    pub(super) fn set_focus(&mut self, act: Act) {
        self.focus = act;
        self.goal = Goal::Focus;
    }

    // ---- Movement ----

    /// Plays the opening, unless the learner turned animation off.
    pub fn open(&mut self) {
        self.opening = Opening::new(self.settings.motion);
    }

    /// Starts an effect over a screen, if the learner is looking at it.
    pub(super) fn animate(&mut self, screen: Screen, kind: Kind) {
        if self.settings.motion == Motion::Full && self.screen == screen {
            self.effect = Some(Effect {
                kind,
                started: Instant::now(),
                before: self.drawn.clone(),
            });
        }
    }

    fn change_motion(&mut self) {
        self.settings.motion = self.settings.motion.next();
        self.notice = Some(self.settings.motion.about().into());
        self.save_settings();
    }

    // ---- Keys ----

    pub fn event(&mut self, event: Event) {
        match event {
            Event::Key(key) if key.kind != KeyEventKind::Release => self.key(key),
            Event::Paste(text) => {
                self.opening = None;
                self.effect = None;
                if let Some(input) = self.focused_input() {
                    input.insert(&text);
                    self.goal = Goal::Focus;
                }
            }
            _ => {}
        }
    }

    fn focused_input(&mut self) -> Option<&mut TextInput> {
        match self.focus {
            Act::Topic => Some(&mut self.topic),
            Act::BookTitle => Some(&mut self.books.title),
            Act::BookAuthor => Some(&mut self.books.author),
            Act::FilePath => Some(&mut self.books.picker.path),
            Act::Answer => self.answer_box(),
            _ => None,
        }
    }

    fn key(&mut self, key: KeyEvent) {
        let ctrl = key.modifiers.contains(KeyModifiers::CONTROL)
            && !key.modifiers.contains(KeyModifiers::ALT);
        // Any key ends whatever is moving. Most keys then do their own job as well, so nothing
        // typed is lost. Enter and the space bar only show the new text at once, because a
        // learner in a hurry to read did not mean to press the button under it.
        let opening = self.opening.take().is_some();
        let decoding = self.effect.take().is_some_and(|e| e.kind == Kind::Decode);
        let hurries = match key.code {
            KeyCode::Enter => true,
            KeyCode::Char(' ') => !self.focus.is_input(),
            _ => false,
        };
        if hurries && (opening || decoding) {
            return;
        }
        match key.code {
            KeyCode::Char('q' | 'c') if ctrl => self.quit = true,
            KeyCode::Esc => self.escape(),
            KeyCode::Enter => self.run(self.focus),
            KeyCode::Tab => self.move_focus(1),
            KeyCode::BackTab => self.move_focus(-1),
            KeyCode::PageDown => self.scroll_by(self.view.height.saturating_sub(2) as isize),
            KeyCode::PageUp => self.scroll_by(-(self.view.height.saturating_sub(2) as isize)),
            KeyCode::Down => self.up_or_down(1),
            KeyCode::Up => self.up_or_down(-1),
            KeyCode::F(MOTION_KEY) => self.change_motion(),
            KeyCode::F(n) => {
                if let Some((_, _, _, screen)) = MENU.iter().find(|m| m.0 == n) {
                    self.go(*screen);
                }
            }
            _ => {
                if let Some(input) = self.focused_input() {
                    if input.key(key) {
                        self.goal = Goal::Focus;
                    }
                } else if !ctrl {
                    let c = match key.code {
                        KeyCode::Char(c) => c.to_ascii_lowercase(),
                        KeyCode::Right => '→',
                        KeyCode::Left => '←',
                        _ => return,
                    };
                    let hit = self
                        .actions()
                        .into_iter()
                        .find(|a| self.hotkey(*a) == Some(c));
                    if let Some(act) = hit {
                        self.set_focus(act);
                        // For a text box, the letter only moves there.
                        if !act.is_input() {
                            self.run(act);
                        }
                    }
                }
            }
        }
    }

    fn move_focus(&mut self, by: isize) {
        let acts = self.actions();
        let at = acts.iter().position(|a| *a == self.focus).unwrap_or(0) as isize;
        let next = (at + by).rem_euclid(acts.len() as isize) as usize;
        self.set_focus(acts[next]);
    }

    /// Moves along a list, or scrolls when the focus is not on one.
    fn up_or_down(&mut self, by: isize) {
        if self.focus.is_item() {
            let acts = self.actions();
            let at = acts.iter().position(|a| *a == self.focus).unwrap_or(0);
            if let Some(next) = at.checked_add_signed(by).and_then(|i| acts.get(i))
                && next.is_item()
            {
                self.set_focus(*next);
                return;
            }
        }
        self.scroll_by(by);
    }

    fn scroll_by(&mut self, by: isize) {
        self.scroll = self.scroll.saturating_add_signed(by);
        self.goal = Goal::Stay;
    }

    fn escape(&mut self) {
        if self.waiting().is_some() {
            self.run(Act::Stop);
        } else {
            match self.screen {
                Screen::Levels => self.go(Screen::Learn),
                Screen::AddFile => self.go(Screen::Books),
                Screen::Quiz | Screen::Example => self.go(Screen::Learn),
                _ => {}
            }
        }
    }

    // ---- Actions ----

    pub fn run(&mut self, act: Act) {
        if !self.actions().contains(&act) {
            return;
        }
        self.notice = None;
        match act {
            Act::Topic | Act::Explain => {
                if self.topic.is_blank() {
                    self.set_focus(Act::Topic);
                } else {
                    self.asked = self.topic.text().trim().to_string();
                    self.versions.clear();
                    self.reset_practice();
                    self.explain(self.settings.level);
                }
            }
            Act::Retry if self.screen == Screen::Books => self.retry_book(),
            Act::Retry if self.screen != Screen::Learn => self.retry_practice(),
            Act::Retry => self.explain(self.asked_level),
            Act::CheckAgain => {
                self.checks += 1;
                self.check_claude();
            }
            Act::Page(i) => {
                let page = self.pages().get(i).cloned();
                if let Some(page) = page {
                    self.notice = Some(match (self.browser)(&page.url) {
                        Ok(()) => format!("Opened in your web browser: {}", page.name),
                        Err(_) => "Your web browser did not open. Copy the address instead.".into(),
                    });
                }
            }
            Act::Deeper => self.show_level(self.shown.deeper()),
            Act::Simpler => self.show_level(self.shown.simpler()),
            Act::Pick(level) => {
                self.settings.level = level;
                self.save_settings();
                self.go(Screen::Learn);
                self.set_focus(Act::Topic);
            }
            Act::Stop => {
                self.stop_job(Some(self.screen));
                if matches!(self.screen, Screen::Quiz | Screen::Example) {
                    self.practice_stopped();
                } else if self.screen != Screen::Learn {
                    self.book_stopped();
                } else if self.explanation().is_some() {
                    // Stopped on the way to another level: the open one is still here.
                    self.point(Screen::Learn, self.reading_focus(), Goal::Anchor);
                } else {
                    // Ready for a different topic: typing replaces the old one.
                    self.topic.select_all();
                    self.set_focus(Act::Topic);
                }
            }
            Act::BookTitle
            | Act::BookAuthor
            | Act::GetSummary
            | Act::OwnFile
            | Act::Book(_)
            | Act::QuickSummary
            | Act::FullRead
            | Act::OtherBook
            | Act::LookOnWeb
            | Act::FilePath
            | Act::SumUpFile
            | Act::Cancel
            | Act::Entry(_) => self.run_book(act),
            _ => self.run_practice(act),
        }
        self.fix_focus();
    }

    /// The web pages listed on this screen.
    fn pages(&self) -> &[WebPage] {
        match self.screen {
            Screen::Books => self.books.pages(),
            _ => self.explanation().map_or(&[], |e| e.research.pages()),
        }
    }

    /// Moves focus off an action that is no longer there.
    fn fix_focus(&mut self) {
        let acts = self.actions();
        if !acts.contains(&self.focus) {
            self.focus = acts[0];
        }
    }

    /// Looks for Claude in the background.
    pub fn check_claude(&mut self) {
        let claude = self.claude.clone();
        self.start(None, move |_, _| Done::Checked(claude.status()));
    }

    fn save_settings(&mut self) {
        if self.store.save(&self.settings).is_err() {
            self.notice =
                Some("Your choice works now, but it could not be saved for next time.".into());
        }
    }

    /// Opens a screen where the learner left it. Work under way carries on.
    pub fn go(&mut self, screen: Screen) {
        // Without Claude there is nothing to do elsewhere yet.
        if screen == self.screen || self.screen == Screen::Setup {
            return;
        }
        self.notice = None;
        let here = Place {
            focus: self.focus,
            scroll: self.scroll,
            goal: Goal::Stay,
        };
        self.left.insert(self.screen, here);
        self.show(screen);
        self.animate(screen, Kind::Switch);
    }

    pub(super) fn show(&mut self, screen: Screen) {
        self.screen = screen;
        let acts = self.actions();
        let start = match screen {
            Screen::Levels => Act::Pick(self.settings.level),
            _ => acts[0],
        };
        let place = match self.left.remove(&screen) {
            // Whoever left through a "back" button does not want it first on their return.
            Some(place)
                if screen != Screen::Levels
                    && place.focus != Act::Leave
                    && acts.contains(&place.focus) =>
            {
                place
            }
            _ => Place {
                focus: start,
                scroll: 0,
                goal: Goal::Focus,
            },
        };
        (self.focus, self.scroll, self.goal) = (place.focus, place.scroll, place.goal);
    }

    /// Points a screen at an action, now or when the learner comes back to it.
    pub(super) fn point(&mut self, screen: Screen, focus: Act, goal: Goal) {
        if self.screen == screen {
            (self.focus, self.goal) = (focus, goal);
        } else {
            self.left.insert(
                screen,
                Place {
                    focus,
                    scroll: 0,
                    goal,
                },
            );
        }
    }

    /// Shows the setup steps if that is what the problem needs.
    pub(super) fn needs_setup(&mut self, problem: &Problem) -> bool {
        self.status = match problem {
            Problem::NotInstalled => Status::NotInstalled,
            Problem::NotSignedIn => Status::NotSignedIn,
            _ => return false,
        };
        self.checks = 0;
        if self.screen != Screen::Setup {
            self.after_setup = self.screen;
        }
        self.show(Screen::Setup);
        true
    }

    /// Moves the open topic to another level, asking Claude only if that version is new.
    fn show_level(&mut self, level: Option<Level>) {
        let Some(level) = level else { return };
        let sinks = level > self.shown;
        if self.version(level).is_some() {
            self.shown = level;
            self.reset_practice();
            self.problem = None;
            self.point(Screen::Learn, self.reading_focus(), Goal::Anchor);
        } else {
            self.explain(level);
        }
        self.animate(Screen::Learn, if sinks { Kind::Dive } else { Kind::Rise });
    }

    /// Where Enter should point while the learner reads.
    fn reading_focus(&self) -> Act {
        let acts = self.actions_on(Screen::Learn);
        let first = [Act::Next, Act::ReadMode, Act::Deeper, Act::Simpler]
            .into_iter()
            .find(|a| acts.contains(a));
        first.unwrap_or(Act::Topic)
    }

    /// Stops offering a worked example for the open explanation.
    pub(super) fn no_example(&mut self) {
        let shown = self.shown;
        if let Some(e) = self.versions.iter_mut().find(|e| e.level == shown) {
            e.has_example = false;
        }
    }

    fn explain(&mut self, level: Level) {
        self.problem = None;
        self.asked_level = level;
        let topic = self.asked.clone();
        let before = level.simpler().and_then(|l| self.version(l)).cloned();
        let explainer = self.explainer.clone();
        self.start(Some(Screen::Learn), move |cancel, progress| {
            Done::Explained(explainer.explain(&topic, level, before.as_ref(), cancel, progress))
        });
        self.set_focus(Act::Stop);
        self.goal = Goal::Anchor;
    }

    // ---- Background work ----

    /// Starts work for a screen, in place of any it already has.
    pub(super) fn start(
        &mut self,
        screen: Option<Screen>,
        work: impl FnOnce(&Cancel, &mut dyn FnMut(Progress)) -> Done + Send + 'static,
    ) {
        self.stop_job(screen);
        self.next_job += 1;
        let id = self.next_job;
        let cancel = Cancel::default();
        self.jobs.push(Job {
            id,
            screen,
            cancel: cancel.clone(),
            progress: Progress::Thinking,
            started: Instant::now(),
        });
        let tx = self.tx.clone();
        let working = self.working.clone();
        std::thread::spawn(move || {
            let _working = working;
            let done = work(&cancel, &mut |p| {
                let _ = tx.send((id, News::Progress(p)));
            });
            let _ = tx.send((id, News::Done(done)));
        });
    }

    /// Says what the work just started for a screen is doing, before it has any news.
    pub(super) fn doing(&mut self, screen: Screen, what: &'static str) {
        if let Some(job) = self.jobs.iter_mut().find(|j| j.screen == Some(screen)) {
            job.progress = Progress::Doing(what);
        }
    }

    pub(super) fn stop_job(&mut self, screen: Option<Screen>) {
        self.jobs.retain(|job| {
            if job.screen == screen {
                job.cancel.cancel();
            }
            job.screen != screen
        });
    }

    /// Stops background work and waits a moment for it, so no Claude is left running.
    pub fn shut_down(&mut self) {
        self.jobs.drain(..).for_each(|j| j.cancel.cancel());
        let start = Instant::now();
        while Arc::strong_count(&self.working) > 1 && start.elapsed() < Duration::from_secs(3) {
            std::thread::sleep(Duration::from_millis(10));
        }
    }

    /// Takes in news from background work. Returns whether anything changed.
    pub fn catch_up(&mut self) -> bool {
        let mut changed = false;
        while let Ok((id, news)) = self.rx.try_recv() {
            // News from work the learner stopped is ignored.
            let Some(at) = self.jobs.iter().position(|j| j.id == id) else {
                continue;
            };
            changed = true;
            match news {
                News::Progress(p) => self.jobs[at].progress = p,
                News::Done(done) => {
                    self.jobs.remove(at);
                    self.finish(done);
                    self.fix_focus();
                }
            }
        }
        changed
    }

    fn finish(&mut self, done: Done) {
        match done {
            Done::Questions(result) => self.questions_ready(result),
            Done::Answer(result) => self.answer_checked(result),
            Done::Example(result) => self.example_ready(result),
            Done::Shelf(shelf) => self.shelf_ready(shelf),
            Done::FileRead(result) => self.file_read(result.map(ReadyText::from)),
            Done::Checked(Status::Ready) => {
                self.status = Status::Ready;
                if self.screen == Screen::Setup {
                    self.show(self.after_setup);
                }
            }
            Done::Checked(status) => {
                self.status = status;
                if self.screen != Screen::Setup {
                    self.show(Screen::Setup);
                }
            }
            Done::Explained(Ok(e)) => {
                self.shown = e.level;
                self.reset_practice();
                self.versions.push(e);
                self.topic.clear();
                self.point(Screen::Learn, self.reading_focus(), Goal::Anchor);
                self.animate(Screen::Learn, Kind::Decode);
            }
            Done::Explained(Err(problem)) => {
                if self.needs_setup(&problem) {
                    return;
                }
                self.problem = Some(problem);
                self.point(Screen::Learn, Act::Retry, Goal::Focus);
            }
        }
    }

    /// How long the screen can wait before it must be drawn again, if at all.
    pub fn next_frame(&self) -> Option<Duration> {
        let ms = Duration::from_millis;
        match self.settings.motion {
            _ if self.opening.is_some() || self.effect.is_some() => Some(ms(33)),
            Motion::Full if self.busy() => Some(ms(80)),
            Motion::Less if self.busy() => Some(ms(400)),
            // Only the seconds change.
            Motion::Off if self.busy() => Some(ms(1000)),
            // The lights at the edges of the window.
            Motion::Full => Some(ms(120)),
            _ => None,
        }
    }

    /// Lets go of whatever has finished moving. Returns whether the screen must be drawn again.
    pub fn settle(&mut self) -> bool {
        let opened = self.opening.take_if(|o| o.is_over()).is_some();
        opened | self.effect.take_if(|e| e.at().is_none()).is_some()
    }
}
