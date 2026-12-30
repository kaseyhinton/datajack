//! What the app knows, and what happens when the learner does something.

use std::collections::HashMap;
use std::ops::Range;
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver, Sender};
use std::time::{Duration, Instant};

use ratatui::buffer::Buffer;
use ratatui::crossterm::event::{
    Event, KeyCode, KeyEvent, KeyEventKind, KeyModifiers, MouseButton, MouseEvent, MouseEventKind,
};
use ratatui::layout::Rect;

use super::books::{Books, ReadyText, Shelf};
use super::doc::{DocLine, Target, box_room};
use super::game::{Play, Played, Prepared};
use super::input::TextInput;
use super::motion::{Effect, Kind, Motion};
use super::opening::Opening;
use super::practice::Practice;
use super::select::{Selection, Spot};
use super::session::Side;
use super::theme::{Colors, Theme};
use crate::books::{BookFile, FileProblem};
use crate::claude::{Cancel, Claude, Problem, Progress, Status, WebPage, Writer};
use crate::history::{History, Session};
use crate::settings::{Settings, Store, WORD_LIMITS};
use crate::teach::{
    Check, Example, Exchange, Explainer, Explanation, Game, GameMaster, Level, Question, Source,
    Tutor,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Screen {
    /// How to get Claude ready.
    Setup,
    Learn,
    Books,
    /// Choosing a book file from this computer.
    AddFile,
    /// Choosing a level, a model and how much moves.
    Settings,
    /// Topics and books from before.
    Saved,
    /// Quick questions about the open topic.
    Quiz,
    /// A worked example for the open topic.
    Example,
    /// A review game on something that was compacted.
    Game,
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

/// The main menu. F1 to F4 also open these, in this order.
pub const MENU: [(&str, Screen); 4] = [
    ("Learn", Screen::Learn),
    ("Books", Screen::Books),
    ("Saved", Screen::Saved),
    ("Settings", Screen::Settings),
];

/// A part of a topic or a book that can be folded away.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Section {
    /// The explanation or the summary.
    Main,
    /// The web pages it was made from.
    Sources,
    /// The follow-up question with this place.
    FollowUp(usize),
    Notes,
}

/// Everything a learner can move to or press.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Act {
    /// The menu at the top.
    Menu,
    /// Fold a section away, or open it again.
    Fold(Section),
    /// Show the settings that few people change, or hide them again.
    More,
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
    /// Have this model write.
    Model(Writer),
    /// Have this much move.
    Motion(Motion),
    /// The box for the most words in an answer.
    Words,
    /// Open the session with this place in the list of past ones.
    Past(usize),
    /// The box for a follow-up question.
    FollowUp,
    Ask,
    StopAsking,
    /// Boil the page down to a short summary, or switch between that and everything.
    Compact,
    /// The box for notes.
    Notes,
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
    /// Back to the explanation, or to the short summary.
    Leave,
    /// Play this review game.
    Play(Game),
    /// Between games about the short summary and about the whole lesson.
    Source,
    /// From the orders to the game itself.
    JackIn,
    /// Put the word with this place in the gap.
    Choice(usize),
    /// The box for everything the learner remembers.
    Dump,
}

impl Act {
    /// Whether this is a box to type in.
    pub fn is_input(self) -> bool {
        matches!(
            self,
            Act::Topic
                | Act::BookTitle
                | Act::BookAuthor
                | Act::FilePath
                | Act::Answer
                | Act::FollowUp
                | Act::Notes
                | Act::Words
                | Act::Dump
        )
    }

    /// Whether Enter starts a new line in this box, instead of sending it.
    pub fn has_lines(self) -> bool {
        matches!(self, Act::Notes | Act::Dump)
    }

    /// Whether this is one of a list, where the arrow keys move up and down.
    pub fn is_item(self) -> bool {
        matches!(
            self,
            Act::Pick(_)
                | Act::More
                | Act::Model(_)
                | Act::Motion(_)
                | Act::Past(_)
                | Act::Page(_)
                | Act::Book(_)
                | Act::QuickSummary
                | Act::FullRead
                | Act::Entry(_)
                | Act::ReadAgain(_)
                | Act::Play(_)
                | Act::Choice(_)
        )
    }
}

/// What a piece of background work is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Slot {
    /// Work the learner need not know about.
    Hidden,
    /// What a screen is waiting to show.
    Page(Screen),
    /// A follow-up question on a screen, which can still be read meanwhile.
    FollowUp(Screen),
    /// Getting the games ready for what was compacted on a screen.
    Prepare(Screen),
}

impl From<Screen> for Slot {
    fn from(screen: Screen) -> Self {
        Slot::Page(screen)
    }
}

/// Work going on in the background.
pub struct Job {
    id: u64,
    pub slot: Slot,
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
    FollowUp(Screen, Result<Exchange, Problem>),
    Compacted(Screen, Result<Vec<String>, Problem>),
    Played(Played),
    Prepared(Prepared),
    Shelf(Shelf),
    FileRead(Result<BookFile, FileProblem>),
}

enum News {
    Progress(Progress),
    Done(Done),
}

/// What the last drawing looked like, so keys can scroll it and the mouse can mark it.
#[derive(Default)]
pub struct View {
    pub height: usize,
    pub lines: usize,
    /// Where on the window the page is.
    pub body: Rect,
    pub page: Vec<DocLine>,
    /// What can be clicked on the page, and in the menu.
    pub spots: Vec<Target>,
    pub tabs: Vec<(Range<u16>, Screen)>,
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
    /// Show the newest answer to a follow-up question.
    Latest,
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
    /// What to come back to on the page when the learner leaves the menu.
    page_focus: Act,
    pub scroll: usize,
    pub goal: Goal,
    pub view: View,
    pub quit: bool,
    /// Something worth a line at the bottom of the screen, until the next action.
    pub notice: Option<String>,
    pub settings: Settings,
    /// Whether the settings that few people change are on screen.
    pub shows_more: bool,
    /// What is typed in the box for the most words.
    pub words: TextInput,
    store: Store,
    /// Where the learner was on the screens they left.
    left: HashMap<Screen, Place>,
    /// Work under way, at most one piece for each slot.
    jobs: Vec<Job>,
    /// Where to go once Claude is ready again.
    after_setup: Screen,

    pub topic: TextInput,
    /// The topic last asked for, and the level it was asked at.
    pub asked: String,
    pub asked_level: Level,
    /// Every version of the open topic so far, and the level of the one on show.
    pub(super) versions: Vec<Explanation>,
    pub(super) shown: Level,
    pub problem: Option<Problem>,
    pub books: Books,
    pub practice: Practice,
    /// The review game under way, or just over.
    pub play: Option<Play>,
    /// What the next game asks about.
    pub source: Source,
    pub(super) master: GameMaster,
    /// Notes and follow-up questions on the open topic, and on the open book.
    pub(super) topic_side: Side,
    pub(super) book_side: Side,
    /// Past sessions, as of when the learner opened the list.
    pub past: Vec<Session>,
    /// The past session that one more press removes.
    pub(super) forgetting: Option<String>,
    pub(super) history: History,
    /// Text marked with the mouse.
    pub selection: Option<Selection>,
    /// What the last look for Claude found.
    pub status: Status,
    /// How many times the learner chose "Check again".
    pub checks: usize,

    /// The opening, while it plays.
    pub opening: Option<Opening>,
    pub effect: Option<Effect>,
    /// The last drawing, before any effect was laid over it.
    pub drawn: Option<Buffer>,

    /// Opens a web address.
    pub browser: fn(&str) -> std::io::Result<()>,
    /// Copies text to the clipboard.
    pub clipboard: fn(&str) -> std::io::Result<()>,
    claude: Claude,
    explainer: Explainer,
    pub(super) tutor: Tutor,
    next_job: u64,
    /// Held by every piece of background work until it has really ended.
    working: Arc<()>,
    tx: Sender<(u64, News)>,
    rx: Receiver<(u64, News)>,
}

impl App {
    pub fn new(claude: Claude, colors: Colors, store: Store) -> Self {
        let (tx, rx) = mpsc::channel();
        let settings = store.load();
        claude.use_writer(settings.writer);
        claude.limit_words(settings.most_words);
        let mut words = TextInput::default();
        if let Some(most) = settings.most_words {
            words.set(&most.to_string());
        }
        App {
            theme: Theme::new(colors),
            screen: Screen::Learn,
            focus: Act::Topic,
            page_focus: Act::Topic,
            scroll: 0,
            goal: Goal::Stay,
            view: View::default(),
            quit: false,
            notice: None,
            settings,
            shows_more: false,
            words,
            history: History::new(store.sessions()),
            store,
            left: HashMap::new(),
            jobs: Vec::new(),
            after_setup: Screen::Learn,
            topic: TextInput::default(),
            asked: String::new(),
            asked_level: Level::Elementary,
            versions: Vec::new(),
            shown: Level::Elementary,
            problem: None,
            books: Books::new(claude.clone()),
            practice: Practice::new(claude.clone()),
            play: None,
            source: Source::default(),
            master: GameMaster::new(claude.clone()),
            topic_side: Side::default(),
            book_side: Side::default(),
            past: Vec::new(),
            forgetting: None,
            selection: None,
            status: Status::Ready,
            checks: 0,
            opening: None,
            effect: None,
            drawn: None,
            browser: crate::browser::open,
            clipboard: crate::clipboard::copy,
            explainer: Explainer::new(claude.clone()),
            tutor: Tutor::new(claude.clone()),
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
        let own = self.job(Slot::Page(screen));
        own.or_else(|| self.file_on_its_way().filter(|_| screen == Screen::Game))
    }

    pub(super) fn job(&self, slot: Slot) -> Option<&Job> {
        self.jobs.iter().find(|j| j.slot == slot)
    }

    /// Whether the look for Claude is still going on.
    pub fn is_checking(&self) -> bool {
        self.job(Slot::Hidden).is_some()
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

    /// Whether nothing was asked for yet, so there is room to choose a level.
    pub fn is_fresh(&self) -> bool {
        self.explanation().is_none() && self.problem.is_none()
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
            Screen::Settings => {
                acts.extend(Level::ALL.map(Act::Pick));
                acts.push(Act::More);
                if self.shows_more {
                    acts.extend(Writer::ALL.map(Act::Model));
                    acts.extend(Motion::ALL.map(Act::Motion));
                    acts.push(Act::Words);
                }
            }
            Screen::Saved => {
                acts.extend((0..self.past.len()).map(Act::Past));
            }
            Screen::Setup => acts.push(Act::CheckAgain),
            Screen::Books => self.book_actions(&mut acts),
            Screen::AddFile => self.file_actions(&mut acts),
            Screen::Quiz => self.quiz_actions(&mut acts),
            Screen::Example => self.lesson_actions(&mut acts),
            Screen::Game => self.game_actions(&mut acts),
            Screen::Learn => {
                acts.extend([Act::Topic, Act::Explain]);
                if self.waiting_on(screen).is_some() {
                    acts.push(Act::Stop);
                } else {
                    if self.problem.is_some() {
                        acts.push(Act::Retry);
                    }
                    if self.is_fresh() {
                        acts.extend(Level::ALL.map(Act::Pick));
                    }
                    if let Some(e) = self.explanation().filter(|_| !self.is_short(screen)) {
                        acts.push(Act::Fold(Section::Main));
                        if !self.is_folded(screen, Section::Main) {
                            self.reading_actions(e, &mut acts);
                            if e.level.simpler().is_some() {
                                acts.push(Act::Simpler);
                            }
                            if e.level.deeper().is_some() {
                                acts.push(Act::Deeper);
                            }
                            self.source_actions(screen, &mut acts);
                        }
                    }
                }
            }
        }
        self.side_actions(screen, &mut acts);
        // Last, so that Tab goes from the end of the page to the menu and back to the start.
        if screen != Screen::Setup {
            acts.push(Act::Menu);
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
            Act::FollowUp => Some('k'),
            Act::Notes => Some('o'),
            Act::Fold(Section::Notes) if self.is_folded(self.screen, Section::Notes) => Some('o'),
            Act::Compact => Some('m'),
            Act::Source => Some('l'),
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
            Act::More => Some('m'),
            Act::Pick(level) => Some((b'0' + level.number()) as char),
            Act::Play(game) => Some((b'1' + game as u8) as char),
            Act::Choice(i @ 0..9) => Some((b'1' + i as u8) as char),
            Act::Page(i @ 0..9) => Some((b'1' + i as u8) as char),
            _ => None,
        }
    }

    pub(super) fn set_focus(&mut self, act: Act) {
        if act == Act::Menu && self.focus != Act::Menu {
            self.page_focus = self.focus;
        }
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

    // ---- The menu ----

    /// The focus on the page, also while the learner is in the menu.
    pub(super) fn focus_on_page(&self) -> Act {
        match self.focus {
            Act::Menu => self.page_focus,
            other => other,
        }
    }

    /// Opens the screen beside this one in the menu, and stays in the menu.
    fn move_menu(&mut self, by: isize) {
        let home = self.tab();
        let at = MENU.iter().position(|m| m.1 == home).unwrap_or(0) as isize;
        let next = (at + by).rem_euclid(MENU.len() as isize) as usize;
        self.open_tab(MENU[next].1);
        self.set_focus(Act::Menu);
    }

    /// The screen in the menu that the learner is in. A topic or a book opened from the list of
    /// saved ones still belongs to that list.
    pub fn tab(&self) -> Screen {
        let base = self.base();
        let from_list = match base {
            Screen::Learn | Screen::Quiz | Screen::Example => self.topic_side.from_list,
            Screen::Books => self.book_side.from_list,
            _ => false,
        };
        match from_list {
            true => Screen::Saved,
            false => base.home(),
        }
    }

    /// Opens a screen that the learner chose in the menu.
    fn open_tab(&mut self, screen: Screen) {
        if matches!(screen, Screen::Learn | Screen::Books) {
            self.side_mut(screen).from_list = false;
        }
        self.go(screen);
    }

    /// Back from the menu to the page.
    fn leave_menu(&mut self) {
        let acts = self.actions();
        let back = Some(self.page_focus).filter(|a| acts.contains(a));
        self.set_focus(back.unwrap_or(acts[0]));
    }

    // ---- Keys ----

    /// Takes in what the learner did. Returns whether it could have changed the screen.
    pub fn event(&mut self, event: Event) -> bool {
        match event {
            Event::Key(key) if key.kind != KeyEventKind::Release => self.key(key),
            Event::Mouse(mouse) => return self.mouse(mouse),
            Event::Resize(..) => self.selection = None,
            Event::Paste(text) => {
                self.opening = None;
                self.effect = None;
                self.selection = None;
                if let Some(input) = self.focused_input() {
                    input.insert(&text);
                    self.typed();
                }
            }
            _ => return false,
        }
        true
    }

    /// Something in the focused box changed.
    fn typed(&mut self) {
        self.goal = Goal::Focus;
        match self.focus {
            Act::Notes => self.touch(self.screen),
            Act::Words => self.words_typed(),
            _ => {}
        }
    }

    /// The most words asked for in the box: None if it is empty, or an error if it makes no sense.
    pub(super) fn words_asked(&self) -> Result<Option<usize>, ()> {
        let text = self.words.text();
        match text.trim() {
            "" => Ok(None),
            n => match n.parse() {
                Ok(n) if WORD_LIMITS.contains(&n) => Ok(Some(n)),
                _ => Err(()),
            },
        }
    }

    /// Uses the new limit at once. A number that is only half typed changes nothing.
    fn words_typed(&mut self) {
        if let Ok(most) = self.words_asked()
            && most != self.settings.most_words
        {
            self.settings.most_words = most;
            self.claude.limit_words(most);
            self.save_settings();
        }
    }

    // ---- Mouse ----

    /// Dragging marks the words of the page and copies them. The wheel scrolls.
    fn mouse(&mut self, mouse: MouseEvent) -> bool {
        const WHEEL: isize = 3;
        match mouse.kind {
            MouseEventKind::ScrollDown => self.scroll_by(WHEEL),
            MouseEventKind::ScrollUp => self.scroll_by(-WHEEL),
            MouseEventKind::Down(MouseButton::Left) => {
                // As with Enter, a click while something moves only ends the movement.
                let moving = self.opening.take().is_some() | self.effect.take().is_some();
                let tabs = &self.view.tabs;
                let tab = tabs.iter().find(|(x, _)| x.contains(&mouse.column));
                if let Some((_, screen)) = tab.filter(|_| mouse.row == 0 && !moving) {
                    self.open_tab(*screen);
                    return true;
                }
                let body = self.view.body;
                let inside = !moving && (body.top()..body.bottom()).contains(&mouse.row);
                self.selection = inside.then(|| Selection::at(self.spot_under(&mouse)));
            }
            MouseEventKind::Drag(MouseButton::Left) if self.selection.is_some() => {
                // Past an edge, the page scrolls along.
                if mouse.row < self.view.body.top() {
                    self.scroll_by(-1);
                } else if mouse.row >= self.view.body.bottom() {
                    self.scroll_by(1);
                }
                let spot = self.spot_under(&mouse);
                if let Some(selection) = &mut self.selection {
                    selection.drag(spot);
                }
            }
            MouseEventKind::Up(MouseButton::Left) => match self.selection.take() {
                Some(s) if s.is_click() => self.click(&mouse),
                other => {
                    self.selection = other;
                    self.copy_selection();
                }
            },
            _ => return false,
        }
        true
    }

    /// Presses whatever is under the mouse. For a text box, a click only moves there.
    fn click(&mut self, mouse: &MouseEvent) {
        let body = self.view.body;
        if !(body.left()..body.right()).contains(&mouse.column) {
            return;
        }
        let spot = self.spot_under(mouse);
        let hit = self.view.spots.iter().find(|t| t.is_at(spot));
        if let Some(act) = hit.map(|t| t.act).filter(|a| self.actions().contains(a)) {
            self.set_focus(act);
            if !act.is_input() {
                self.run(act);
            }
        }
    }

    /// The nearest spot on the page to the mouse.
    fn spot_under(&self, mouse: &MouseEvent) -> Spot {
        let body = self.view.body;
        let row = mouse.row.clamp(body.top(), body.bottom().max(1) - 1) - body.top();
        let column = mouse.column.clamp(body.left(), body.right().max(1) - 1) - body.left();
        let last = self.view.page.len().saturating_sub(1);
        ((self.scroll + row as usize).min(last), column as usize)
    }

    fn copy_selection(&mut self) {
        let Some(selection) = &self.selection else {
            return;
        };
        let text = selection.text(&self.view.page);
        if text.is_empty() {
            self.selection = None;
            return;
        }
        self.notice = Some(match (self.clipboard)(&text) {
            Ok(()) => "Copied to the clipboard.".into(),
            Err(_) => "The clipboard could not be reached, so nothing was copied.".into(),
        });
    }

    fn focused_input(&mut self) -> Option<&mut TextInput> {
        match self.focus {
            Act::Topic => Some(&mut self.topic),
            Act::BookTitle => Some(&mut self.books.title),
            Act::BookAuthor => Some(&mut self.books.author),
            Act::FilePath => Some(&mut self.books.picker.path),
            Act::Answer | Act::Dump => self.answer_box(),
            Act::FollowUp => Some(&mut self.side_mut(self.screen).question),
            Act::Notes => Some(&mut self.side_mut(self.screen).notes),
            Act::Words => Some(&mut self.words),
            _ => None,
        }
    }

    fn key(&mut self, key: KeyEvent) {
        let ctrl = key.modifiers.contains(KeyModifiers::CONTROL)
            && !key.modifiers.contains(KeyModifiers::ALT);
        // With text marked, Ctrl+C means copy. Any other key lets go of the mark.
        if self.selection.is_some() && ctrl && key.code == KeyCode::Char('c') {
            self.copy_selection();
            return;
        }
        if self.selection.take().is_some() {
            self.notice = None;
        }
        if key.code != KeyCode::Delete && self.forgetting.take().is_some() {
            self.notice = None;
        }
        // Any key ends whatever is moving. Most keys then do their own job as well, so nothing
        // typed is lost. Enter and the space bar only show the new text at once, because a
        // learner in a hurry to read did not mean to press the button under it.
        let opening = self.opening.take().is_some();
        let decoding = self
            .effect
            .take()
            .is_some_and(|e| matches!(e.kind, Kind::Decode | Kind::Type));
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
            KeyCode::Enter if self.focus.has_lines() => {
                if let Some(input) = self.focused_input() {
                    input.insert("\n");
                }
                self.typed();
            }
            KeyCode::Enter => self.run(self.focus),
            KeyCode::Delete if matches!(self.focus, Act::Past(_)) => {
                if let Act::Past(at) = self.focus {
                    self.forget_past(at);
                }
            }
            KeyCode::Tab => self.move_focus(1),
            KeyCode::BackTab => self.move_focus(-1),
            KeyCode::PageDown => self.scroll_by(self.view.height.saturating_sub(2) as isize),
            KeyCode::PageUp => self.scroll_by(-(self.view.height.saturating_sub(2) as isize)),
            KeyCode::Down => self.up_or_down(1),
            KeyCode::Up => self.up_or_down(-1),
            KeyCode::Left if self.focus == Act::Menu => self.move_menu(-1),
            KeyCode::Right if self.focus == Act::Menu => self.move_menu(1),
            KeyCode::F(n) => {
                let at = (n as usize).checked_sub(1);
                if let Some((_, screen)) = at.and_then(|i| MENU.get(i)) {
                    self.open_tab(*screen);
                }
            }
            _ => {
                if let Some(input) = self.focused_input() {
                    if input.key(key) {
                        self.typed();
                    }
                } else if !ctrl {
                    let c = match key.code {
                        KeyCode::Char(c) => c.to_ascii_lowercase(),
                        KeyCode::Right => '→',
                        KeyCode::Left => '←',
                        _ => return,
                    };
                    if let Some(section) = self.section_here().filter(|_| c == 'c') {
                        self.fold_or_open(section);
                        return;
                    }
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
    /// At the top of the page, up goes on into the menu.
    fn up_or_down(&mut self, by: isize) {
        if self.focus == Act::Menu {
            if by > 0 {
                self.leave_menu();
            }
            return;
        }
        if self.focus.has_lines() {
            let room = box_room(self.view.body.width as usize);
            let input = self.focused_input();
            if input.is_some_and(|i| i.move_row(by, room)) {
                self.goal = Goal::Focus;
                return;
            }
        }
        // The box for the number of words is one more line of the settings.
        let in_list = |act: Act| act.is_item() || act == Act::Words;
        if in_list(self.focus) {
            let acts = self.actions();
            let at = acts.iter().position(|a| *a == self.focus).unwrap_or(0);
            if let Some(next) = at.checked_add_signed(by).and_then(|i| acts.get(i))
                && in_list(*next)
            {
                self.set_focus(*next);
                return;
            }
        }
        if by < 0 && self.scroll == 0 && self.screen != Screen::Setup {
            self.set_focus(Act::Menu);
            return;
        }
        self.scroll_by(by);
    }

    fn scroll_by(&mut self, by: isize) {
        self.scroll = self.scroll.saturating_add_signed(by);
        self.goal = Goal::Stay;
    }

    /// Whether Esc leads to the menu right now.
    pub fn has_menu_on_esc(&self) -> bool {
        matches!(
            self.screen,
            Screen::Learn | Screen::Books | Screen::Saved | Screen::Settings
        ) && !matches!(self.focus, Act::Notes | Act::FollowUp | Act::Menu)
            && !self.shows_bar()
    }

    fn escape(&mut self) {
        if self.focus == Act::Menu {
            self.leave_menu();
        } else if self.waiting().is_some() {
            self.run(Act::Stop);
        } else if matches!(self.focus, Act::Notes | Act::FollowUp) {
            // Out of the box, so that letters press buttons again. The page stays where it is.
            self.focus = self.focus_beside(self.focus);
        } else if self.focus == Act::Dump {
            self.set_focus(Act::CheckAnswer);
        } else if self.is_following_up(self.screen) {
            self.stop_asking();
        } else {
            match self.screen {
                Screen::AddFile => self.go(Screen::Books),
                Screen::Quiz | Screen::Example => self.go(Screen::Learn),
                Screen::Game => self.leave_game(),
                Screen::Setup => {}
                // Back to the list that this topic or book was opened from.
                _ if self.tab() != self.screen => {
                    self.go(self.tab());
                    self.set_focus(Act::Menu);
                }
                _ => self.set_focus(Act::Menu),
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
                    self.put_away(Screen::Learn);
                    self.asked = self.topic.text().trim().to_string();
                    self.versions.clear();
                    self.reset_practice();
                    self.explain(self.settings.level);
                }
            }
            Act::Retry if self.screen == Screen::Books => self.retry_book(),
            Act::Retry if self.screen == Screen::Game => self.retry_game(),
            Act::Retry if self.screen != Screen::Learn => self.retry_practice(),
            Act::Retry => self.explain(self.asked_level),
            Act::CheckAgain => {
                self.checks += 1;
                self.check_claude();
            }
            Act::Page(i) => {
                let page = self.pages(self.screen).get(i).cloned();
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
            Act::Model(writer) => {
                self.settings.writer = writer;
                self.claude.use_writer(writer);
                self.notice = Some(format!("{} writes for you from now on.", writer.name()));
                self.save_settings();
            }
            Act::Motion(motion) => {
                self.settings.motion = motion;
                self.notice = Some(motion.about().into());
                self.save_settings();
            }
            Act::Menu => self.leave_menu(),
            Act::More => self.shows_more = !self.shows_more,
            Act::Fold(section) => self.fold_or_open(section),
            Act::Past(at) => self.open_past(at),
            Act::FollowUp | Act::Ask => self.ask_follow_up(),
            Act::StopAsking => self.stop_asking(),
            Act::Compact => self.compact(),
            // Whatever is typed there is used at once.
            Act::Notes | Act::Words | Act::Dump => {}
            Act::Stop => {
                self.stop_job(self.screen);
                if self.screen == Screen::Game {
                    self.game_stopped();
                } else if matches!(self.screen, Screen::Quiz | Screen::Example) {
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
            Act::Play(_) | Act::Source => self.run_game(act),
            _ if self.screen == Screen::Game => self.run_game(act),
            _ => self.run_practice(act),
        }
        self.fix_focus();
    }

    /// The web pages listed on a screen: those of the page itself, then those of each answer
    /// to a follow-up question.
    pub(super) fn pages(&self, screen: Screen) -> Vec<WebPage> {
        let own = match screen {
            Screen::Books => self.books.pages(),
            _ => self.explanation().map_or(&[][..], |e| e.research.pages()),
        };
        let chat = self.side(screen).chat.iter();
        let more = chat.flat_map(|x| x.research.pages());
        own.iter().chain(more).cloned().collect()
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
        self.start(Slot::Hidden, move |_, _| Done::Checked(claude.status()));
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
            if self.focus == Act::Menu {
                self.leave_menu();
            }
            return;
        }
        self.notice = None;
        let here = Place {
            focus: self.focus_on_page(),
            scroll: self.scroll,
            goal: Goal::Stay,
        };
        self.left.insert(self.screen, here);
        let from = (self.tab() == Screen::Saved)
            .then(|| self.side(self.base()).id.clone())
            .flatten();
        if screen == Screen::Saved {
            self.keep_all();
            self.past = self.history.list();
        }
        self.show(screen);
        // The list opens at the topic or book the learner comes back from.
        if screen == Screen::Saved
            && let Some(at) = self.past.iter().position(|s| Some(&s.id) == from.as_ref())
        {
            self.set_focus(Act::Past(at));
        }
        self.animate(screen, Kind::Switch);
    }

    pub(super) fn show(&mut self, screen: Screen) {
        self.screen = screen;
        self.selection = None;
        let acts = self.actions();
        let start = match screen {
            Screen::Settings => Act::Pick(self.settings.level),
            _ => acts[0],
        };
        let place = match self.left.remove(&screen) {
            // Whoever left through a "back" button does not want it first on their return.
            Some(place)
                if !matches!(screen, Screen::Settings | Screen::Saved)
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
        if self.screen == screen && self.focus == Act::Menu {
            // A learner who is in the menu stays there.
            (self.page_focus, self.goal) = (focus, goal);
        } else if self.screen == screen {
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

    /// The action a screen points at, now or when the learner comes back to it.
    pub(super) fn focus_on(&self, screen: Screen) -> Option<Act> {
        match self.screen == screen {
            true => Some(self.focus_on_page()),
            false => self.left.get(&screen).map(|place| place.focus),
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
            self.touch(Screen::Learn);
            self.point(Screen::Learn, self.reading_focus(), Goal::Anchor);
        } else {
            self.explain(level);
        }
        self.animate(Screen::Learn, if sinks { Kind::Dive } else { Kind::Rise });
    }

    /// Where Enter should point while the learner reads.
    pub(super) fn reading_focus(&self) -> Act {
        let acts = self.actions_on(Screen::Learn);
        if self.is_short(Screen::Learn) {
            return self.short_focus(Screen::Learn);
        }
        let first = [Act::Next, Act::ReadMode, Act::Deeper, Act::Simpler]
            .into_iter()
            .find(|a| acts.contains(a));
        let folded = Act::Fold(Section::Main);
        first.unwrap_or(match acts.contains(&folded) {
            true => folded,
            false => Act::Topic,
        })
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
        // A short summary under way would leave the new version out.
        if self.topic_side.compacting {
            self.stop_job(Slot::FollowUp(Screen::Learn));
        }
        let topic = self.asked.clone();
        let before = level.simpler().and_then(|l| self.version(l)).cloned();
        let explainer = self.explainer.clone();
        self.start(Screen::Learn, move |cancel, progress| {
            Done::Explained(explainer.explain(&topic, level, before.as_ref(), cancel, progress))
        });
        self.set_focus(Act::Stop);
        self.goal = Goal::Anchor;
    }

    // ---- Background work ----

    /// Starts work, in place of any there already is of the same kind.
    pub(super) fn start(
        &mut self,
        slot: impl Into<Slot>,
        work: impl FnOnce(&Cancel, &mut dyn FnMut(Progress)) -> Done + Send + 'static,
    ) {
        let slot = slot.into();
        self.stop_job(slot);
        self.next_job += 1;
        let id = self.next_job;
        let cancel = Cancel::default();
        self.jobs.push(Job {
            id,
            slot,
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

    /// Says what the work just started is doing, before it has any news.
    pub(super) fn doing(&mut self, slot: impl Into<Slot>, what: &'static str) {
        let slot = slot.into();
        if let Some(job) = self.jobs.iter_mut().find(|j| j.slot == slot) {
            job.progress = Progress::Doing(what);
        }
    }

    pub(super) fn stop_job(&mut self, slot: impl Into<Slot>) {
        let slot = slot.into();
        self.jobs.retain(|job| {
            if job.slot == slot {
                job.cancel.cancel();
            }
            job.slot != slot
        });
    }

    /// Saves what is not saved yet. Then stops background work and waits a moment for it, so no
    /// Claude is left running.
    pub fn shut_down(&mut self) {
        self.keep_all();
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
        // The page is about to change under whatever is marked.
        self.selection = None;
        match done {
            Done::FollowUp(screen, result) => self.followed_up(screen, result),
            Done::Compacted(screen, result) => self.compacted(screen, result),
            Done::Played(news) => self.played(news),
            Done::Prepared(news) => self.prepared(news),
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
                self.unfold(Screen::Learn, Section::Main);
                self.topic_side.outdate();
                self.drop_game(Screen::Learn);
                self.topic.clear();
                self.keep(Screen::Learn);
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

    /// Whether there is a bar on the screen that shows Claude is working.
    fn shows_bar(&self) -> bool {
        self.waiting().is_some() || self.is_following_up(self.screen)
    }

    /// How long the screen can wait before it must be drawn again, if at all.
    pub fn next_frame(&self) -> Option<Duration> {
        let ms = Duration::from_millis;
        match self.settings.motion {
            _ if self.opening.is_some() || self.effect.is_some() => Some(ms(33)),
            Motion::Full if self.shows_bar() => Some(ms(60)),
            _ if self.busy() => Some(ms(500)),
            // Nothing moves while the learner reads.
            _ => None,
        }
    }

    /// Lets go of whatever has finished moving, and saves notes once the learner pauses.
    /// Returns whether the screen must be drawn again.
    pub fn settle(&mut self) -> bool {
        let opened = self.opening.take_if(|o| o.is_over()).is_some();
        let kept = self.keep_settled();
        opened | kept | self.effect.take_if(|e| e.at().is_none()).is_some()
    }
}
