//! Playing a review game on something that was compacted.

use super::app::{Act, App, Done, Goal, Job, Screen, Section, Slot};
use super::input::TextInput;
use super::motion::Kind;
use super::story::{self, Who};
use crate::claude::Problem;
use crate::history::{self, PASS, Review};
use crate::teach::{
    Bank, Cartridge, Corrupted, Damage, Debrief, Dumped, Game, IceVerdict, LAYERS, Layer, Response,
    Ruling, Source, Statement, Strike, Turn, percent, plant, signal,
};

/// What became of a wiped word.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fix {
    /// Right at once.
    Clean,
    /// Right the second time.
    Patched,
    Lost,
}

/// A corrupted file being restored.
pub struct Repair {
    pub file: Corrupted,
    /// The gap on show.
    pub at: usize,
    /// One for each gap that is over.
    pub fixes: Vec<Fix>,
    /// Whether the first try at this gap was wrong.
    pub tried: bool,
}

impl Repair {
    /// How the gap on show ended, if it has.
    pub fn fix(&self) -> Option<Fix> {
        self.fixes.get(self.at).copied()
    }

    pub fn score(&self) -> u8 {
        let points = self.fixes.iter().map(|f| match f {
            Fix::Clean => 2,
            Fix::Patched => 1,
            Fix::Lost => 0,
        });
        percent(points.sum(), 2 * self.file.gaps.len())
    }
}

/// What became of a statement.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Find {
    /// True, and the learner said so.
    Cleared,
    /// False, found, and put right at once.
    Fixed,
    /// The same, the second time.
    Patched,
    /// False and found, but not put right.
    Caught,
    /// True, but the learner took it for a lie.
    FalseAlarm,
    /// False, but the learner took it for true.
    Missed,
}

/// A search for false statements.
pub struct Hunt {
    pub statements: Vec<Statement>,
    /// The statement on show.
    pub at: usize,
    /// One for each statement that is over.
    pub finds: Vec<Find>,
    /// Whether the learner found the lie on show, and is to put it right.
    pub caught: bool,
    /// Whether the first try at that was wrong.
    pub tried: bool,
}

impl Hunt {
    pub fn find(&self) -> Option<Find> {
        self.finds.get(self.at).copied()
    }

    pub fn score(&self) -> u8 {
        let points = self.finds.iter().map(|f| match f {
            Find::Cleared | Find::Fixed => 3,
            Find::Patched => 2,
            Find::Caught => 1,
            Find::FalseAlarm | Find::Missed => 0,
        });
        percent(points.sum(), 3 * self.statements.len())
    }
}

/// A game under way, or just over.
pub struct Play {
    pub game: Game,
    /// The screen with the topic or the book it is about.
    pub home: Screen,
    pub(super) with: Cartridge,
    /// What the learner is told before it, and how many games they finished by then.
    pub orders: Vec<(Who, String)>,
    pub played: usize,
    /// The answer, the claim or the defence being typed.
    pub input: TextInput,
    pub problem: Option<Problem>,
    pub damage: Damage,
    pub repair: Option<Repair>,
    pub hunt: Option<Hunt>,
    /// Whether the learner went from the orders to the file.
    pub inside: bool,
    pub dumped: Option<Dumped>,
    pub claim: String,
    /// Why the claim was turned down.
    pub refused: Option<String>,
    pub layers: Vec<Layer>,
    pub verdict: Option<IceVerdict>,
    /// What was sent to Pip. The explanation comes first, and the last one may not be sent yet.
    pub turns: Vec<Turn>,
    pub debrief: Option<Debrief>,
    /// Set once the game is over.
    pub score: Option<u8>,
}

impl Play {
    /// Whether there is something to play with.
    pub fn is_dealt(&self) -> bool {
        self.repair.is_some() || self.hunt.is_some()
    }

    /// Whether it is a game that waits for what is being prepared.
    fn waits(&self) -> bool {
        self.game.is_prepared() && !self.is_dealt()
    }

    /// The box to type in at this point.
    fn input_box(&self) -> Act {
        match self.game {
            Game::Blackout => Act::Dump,
            Game::Uplink if self.turns.len() == 1 => Act::Dump,
            _ => Act::Answer,
        }
    }
}

/// What Claude sent back for a game.
pub(super) enum Played {
    Dump(Result<Dumped, Problem>),
    Strike(Result<Strike, Problem>),
    Reply(Result<Response, Problem>),
}

/// What was prepared for the games of one topic or book.
pub(super) struct Prepared {
    home: Screen,
    id: Option<String>,
    /// The short summary it was made from.
    recap: Vec<String>,
    bank: Bank,
    problem: Option<Problem>,
}

/// What is sent when the learner has no answer to an attack.
const CONCEDE: &str = "I have no answer to this one.";
/// What Pip hears when the learner cannot answer.
const NO_IDEA: &str = "I do not know.";

impl App {
    /// The screen that holds the open topic or book: this one, or the one a game is about.
    pub(super) fn base(&self) -> Screen {
        match &self.play {
            Some(play) if self.screen == Screen::Game => play.home,
            _ => self.screen,
        }
    }

    pub(super) fn game_actions(&self, acts: &mut Vec<Act>) {
        let Some(play) = &self.play else {
            acts.push(Act::Leave);
            return;
        };
        if self.waiting_on(Screen::Game).is_some() {
            acts.push(Act::Stop);
            return;
        }
        if play.score.is_some() {
            acts.extend([Act::Leave, Act::Again]);
            return;
        }
        let typing = [Act::Answer, Act::CheckAnswer, Act::DontKnow];
        match play.game {
            Game::DeadSector | Game::Trojan if !play.is_dealt() => {}
            Game::DeadSector | Game::Trojan if !play.inside => acts.push(Act::JackIn),
            Game::DeadSector => {
                let Some(repair) = &play.repair else { return };
                let choices = repair.file.gaps[repair.at].choices.len();
                if repair.fix().is_some() {
                    acts.push(Act::NextQuestion);
                } else if choices > 0 {
                    acts.extend((0..choices).map(Act::Choice));
                    acts.push(Act::DontKnow);
                } else {
                    acts.extend(typing);
                }
            }
            Game::Trojan => match &play.hunt {
                Some(hunt) if hunt.find().is_some() => acts.push(Act::NextQuestion),
                Some(hunt) if hunt.caught => acts.extend(typing),
                _ => acts.extend([Act::Choice(0), Act::Choice(1)]),
            },
            Game::Blackout => acts.extend([Act::Dump, Act::CheckAnswer]),
            Game::Firewall | Game::Uplink => {
                acts.extend([play.input_box(), Act::CheckAnswer]);
                if !play.layers.is_empty() || play.turns.len() > 1 {
                    acts.push(Act::DontKnow);
                }
            }
        }
        if play.problem.is_some() {
            acts.push(Act::Retry);
        }
        acts.push(Act::Leave);
    }

    pub(super) fn run_game(&mut self, act: Act) {
        match act {
            Act::Play(game) => self.start_game(game),
            Act::Source => {
                self.source = match self.source {
                    Source::Summary => Source::Lesson,
                    Source::Lesson => Source::Summary,
                }
            }
            Act::Again => {
                if let Some(play) = self.play.take() {
                    let home = play.home;
                    self.new_game(play.game, home);
                }
            }
            Act::Leave => self.leave_game(),
            Act::Choice(i) => {
                let Some(play) = &self.play else { return };
                if play.game == Game::Trojan {
                    self.call_statement(i == 1);
                    return;
                }
                let gap = |r: &Repair| r.file.gaps[r.at].choices.get(i).cloned();
                if let Some(word) = play.repair.as_ref().and_then(gap) {
                    self.fill_gap(Some(&word));
                }
            }
            Act::JackIn => {
                if let Some(play) = &mut self.play {
                    play.inside = true;
                }
                self.show_next();
            }
            Act::NextQuestion => self.next_part(),
            Act::DontKnow => match &mut self.play {
                Some(play) if !play.game.is_prepared() => {
                    let words = match play.game {
                        Game::Uplink => NO_IDEA,
                        _ => CONCEDE,
                    };
                    play.input.set(words);
                    self.send_to_game();
                }
                _ => self.try_words(None),
            },
            Act::Answer | Act::CheckAnswer => match &self.play {
                Some(play) if !play.game.is_prepared() => self.send_to_game(),
                Some(play) if play.input.is_blank() => self.set_focus(Act::Answer),
                Some(play) => {
                    let answer = play.input.text();
                    self.try_words(Some(&answer));
                }
                None => {}
            },
            _ => {}
        }
    }

    /// Goes on with this game if it was left part way, or starts a new one.
    fn start_game(&mut self, game: Game) {
        let home = self.screen;
        let same = |p: &Play| (p.game, p.home, p.with.source) == (game, home, self.source);
        let goes_on = |p: &Play| same(p) && p.score.is_none();
        if self.play.as_ref().is_some_and(goes_on) {
            self.go(Screen::Game);
        } else {
            self.new_game(game, home);
        }
    }

    /// What games on the open topic or book are about.
    fn cartridge(&self, home: Screen) -> Option<Cartridge> {
        let side = self.side(home);
        Some(Cartridge {
            source: self.source,
            subject: self.subject(home)?,
            chat: side.chat.clone(),
            recap: side.recap.clone(),
        })
    }

    fn new_game(&mut self, game: Game, home: Screen) {
        let Some(with) = self.cartridge(home) else {
            return;
        };
        self.stop_job(Screen::Game);
        // The story goes on from one topic to the next.
        let played = self.history.list().iter().map(|s| s.reviews.len()).sum();
        let orders = story::briefing(game, &self.title_on(home), played);
        let side = self.side(home);
        let restored = |r: &&Review| r.game == Game::DeadSector && r.score >= PASS;
        let damage = Damage::after(side.reviews.iter().filter(restored).count());
        self.play = Some(Play {
            game,
            home,
            with,
            orders,
            played,
            input: match game {
                Game::Blackout | Game::Uplink => TextInput::many_lines(),
                _ => TextInput::default(),
            },
            problem: None,
            damage,
            repair: None,
            hunt: None,
            inside: false,
            dumped: None,
            claim: String::new(),
            refused: None,
            layers: Vec::new(),
            verdict: None,
            turns: match game {
                Game::Uplink => vec![Turn::default()],
                _ => Vec::new(),
            },
            debrief: None,
            score: None,
        });
        self.go(Screen::Game);
        match game.is_prepared() {
            true => self.open_file(),
            false => self.back_to_box(),
        }
        self.animate(Screen::Game, Kind::Type);
    }

    /// Throws a game away when what it is about changes or goes.
    pub(super) fn drop_game(&mut self, home: Screen) {
        if self.play.as_ref().is_some_and(|p| p.home == home) && self.screen != Screen::Game {
            self.stop_job(Screen::Game);
            self.play = None;
        }
    }

    pub(super) fn leave_game(&mut self) {
        let home = self.play.as_ref().map_or(Screen::Learn, |p| p.home);
        self.go(home);
    }

    pub(super) fn retry_game(&mut self) {
        match &self.play {
            Some(play) if play.game.is_prepared() => self.open_file(),
            _ => self.send_to_game(),
        }
    }

    pub(super) fn game_stopped(&mut self) {
        if self.play.as_ref().is_some_and(|p| !p.game.is_prepared()) {
            self.back_to_box();
            return;
        }
        // With no file there is nothing to go on with.
        self.leave_game();
        self.play = None;
    }

    /// Lets the learner type, or type on.
    fn back_to_box(&mut self) {
        let input = self.play.as_ref().map_or(Act::Leave, Play::input_box);
        self.point(Screen::Game, input, Goal::Anchor);
    }

    // ---- Asking Claude ----

    /// Gets everything ready that games on what was compacted can do without Claude for later.
    pub(super) fn prepare(&mut self, home: Screen) {
        let (id, recap, bank) = {
            let side = self.side(home);
            (side.id.clone(), side.recap.clone(), side.bank.clone())
        };
        let with = self.cartridge(home);
        let Some(with) = with.filter(|_| !recap.is_empty() && !bank.is_full()) else {
            return;
        };
        let master = self.master.clone();
        self.start(Slot::Prepare(home), move |cancel, _| {
            let (bank, problem) = master.prepare(&with, bank, cancel);
            Done::Prepared(Prepared {
                home,
                id,
                recap,
                bank,
                problem,
            })
        });
        self.doing(Slot::Prepare(home), "Scanning the file");
    }

    /// Keeps what was prepared, also for a topic that the learner has left by now.
    pub(super) fn prepared(&mut self, news: Prepared) {
        let saved = news.id.as_ref().and_then(|id| self.history.load(id));
        if let Some(mut session) = saved.filter(|s| s.recap == news.recap) {
            session.bank = news.bank.clone();
            // If this fails, it is only prepared once more another day.
            let _ = self.history.save(&session);
        }
        for past in &mut self.past {
            if Some(&past.id) == news.id.as_ref() && past.recap == news.recap {
                past.bank = news.bank.clone();
            }
        }
        let side = self.side_mut(news.home);
        if side.id != news.id || side.recap != news.recap {
            return;
        }
        side.bank = news.bank;
        let waits = |p: &Play| p.home == news.home && p.waits();
        if !self.play.as_ref().is_some_and(waits) || self.deal() {
            return;
        }
        let problem = news.problem;
        let problem = problem.unwrap_or(Problem::Other("The file came back empty.".into()));
        self.game_trouble(problem);
    }

    /// The work that a game is waiting for, if its file is still being prepared.
    pub(super) fn file_on_its_way(&self) -> Option<&Job> {
        let play = self.play.as_ref()?;
        self.job(Slot::Prepare(play.home)).filter(|_| play.waits())
    }

    pub(super) fn is_preparing(&self, home: Screen) -> bool {
        self.job(Slot::Prepare(home)).is_some()
    }

    /// Opens a file to work on, at once if it is ready.
    fn open_file(&mut self) {
        let Some(play) = &mut self.play else { return };
        play.problem = None;
        let home = play.home;
        if self.deal() {
            return;
        }
        if !self.is_preparing(home) {
            self.prepare(home);
        }
        self.point(Screen::Game, Act::Stop, Goal::Anchor);
    }

    /// Takes what this game needs from what was prepared. Returns whether there was any.
    fn deal(&mut self) -> bool {
        let Some(play) = &self.play else { return false };
        let side = self.side(play.home);
        let round = side.reviews.iter().filter(|r| r.game == play.game).count();
        let source = play.with.source;
        let (mut repair, mut hunt) = (None, None);
        if play.game == Game::Trojan {
            hunt = side.bank.lies(source).map(|lies| Hunt {
                statements: plant(lies, round),
                at: 0,
                finds: Vec::new(),
                caught: false,
                tried: false,
            });
        } else {
            repair = side.bank.get(source).map(|all| Repair {
                file: all.deal(play.damage, round),
                at: 0,
                fixes: Vec::new(),
                tried: false,
            });
        }
        let Some(play) = &mut self.play else {
            return false;
        };
        (play.repair, play.hunt) = (repair, hunt);
        if !play.is_dealt() {
            return false;
        }
        self.point(Screen::Game, Act::JackIn, Goal::Focus);
        true
    }

    /// Sends what is in the box: a memory, a claim, a defence, or something for Pip.
    fn send_to_game(&mut self) {
        let Some(play) = &mut self.play else { return };
        if play.input.is_blank() {
            let empty = play.input_box();
            self.set_focus(empty);
            return;
        }
        play.problem = None;
        play.refused = None;
        let text = play.input.text().trim().to_string();
        let (with, master) = (play.with.clone(), self.master.clone());
        let doing = if play.game == Game::Blackout {
            self.start(Screen::Game, move |cancel, _| {
                Done::Played(Played::Dump(master.read_dump(&with, &text, cancel)))
            });
            "Rebuilding the file from your memory"
        } else if play.game == Game::Uplink {
            if let Some(turn) = play.turns.last_mut() {
                turn.answer = text;
            }
            let turns = play.turns.clone();
            self.start(Screen::Game, move |cancel, _| {
                Done::Played(Played::Reply(master.listen(&with, &turns, cancel)))
            });
            "Pip is listening"
        } else {
            let doing = match play.layers.last_mut() {
                Some(layer) => {
                    layer.defence = text;
                    "Testing your defence"
                }
                None => {
                    play.claim = text;
                    "Looking for a way in"
                }
            };
            let (claim, layers) = (play.claim.clone(), play.layers.clone());
            self.start(Screen::Game, move |cancel, _| {
                let strike = master.strike(&with, &claim, &layers, cancel);
                Done::Played(Played::Strike(strike))
            });
            doing
        };
        self.doing(Screen::Game, doing);
        self.point(Screen::Game, Act::Stop, Goal::Focus);
    }

    pub(super) fn played(&mut self, news: Played) {
        let Some(play) = &mut self.play else { return };
        let problem = match news {
            Played::Dump(Ok(dumped)) => {
                let score = dumped.score();
                play.dumped = Some(dumped);
                self.finish_game(score);
                return;
            }
            Played::Strike(Ok(strike)) => {
                self.struck(strike);
                return;
            }
            Played::Reply(Ok(reply)) => {
                self.heard(reply);
                return;
            }
            Played::Dump(Err(p)) | Played::Strike(Err(p)) | Played::Reply(Err(p)) => p,
        };
        self.game_trouble(problem);
    }

    fn game_trouble(&mut self, problem: Problem) {
        if !self.needs_setup(&problem) {
            if let Some(play) = &mut self.play {
                play.problem = Some(problem);
            }
            self.point(Screen::Game, Act::Retry, Goal::Focus);
        }
    }

    // ---- Going through a file ----

    fn show_next(&mut self) {
        match self.play.as_ref().map(|p| p.game) {
            Some(Game::Trojan) => {
                self.point(Screen::Game, Act::Choice(0), Goal::Anchor);
                self.animate(Screen::Game, Kind::Decode);
            }
            _ => self.show_gap(),
        }
    }

    /// Tries what the learner typed. None gives up.
    fn try_words(&mut self, answer: Option<&str>) {
        match self.play.as_ref().map(|p| p.game) {
            Some(Game::Trojan) => self.mend_statement(answer),
            _ => self.fill_gap(answer),
        }
    }

    /// Goes on to the next gap or statement, or to the result.
    fn next_part(&mut self) {
        let Some(play) = &mut self.play else { return };
        let (at, count, tried) = match (&mut play.repair, &mut play.hunt) {
            (Some(r), _) => (&mut r.at, r.file.gaps.len(), &mut r.tried),
            (_, Some(h)) => (&mut h.at, h.statements.len(), &mut h.tried),
            _ => return,
        };
        if *at + 1 < count {
            *at += 1;
            *tried = false;
            if let Some(hunt) = &mut play.hunt {
                hunt.caught = false;
            }
            self.show_next();
            return;
        }
        let repaired = play.repair.as_ref().map(Repair::score);
        let score = repaired.or(play.hunt.as_ref().map(Hunt::score));
        self.finish_game(score.unwrap_or(0));
    }

    /// Shows how the gap or statement on show ended.
    fn show_end(&mut self, good: bool) {
        self.point(Screen::Game, Act::NextQuestion, Goal::Focus);
        let effect = match good {
            true => Kind::Win,
            false => Kind::Decode,
        };
        self.animate(Screen::Game, effect);
    }

    // ---- Dead Sector Recovery ----

    fn show_gap(&mut self) {
        let Some(repair) = self.play.as_ref().and_then(|p| p.repair.as_ref()) else {
            return;
        };
        let focus = match repair.file.gaps[repair.at].choices.is_empty() {
            true => Act::Answer,
            false => Act::Choice(0),
        };
        self.point(Screen::Game, focus, Goal::Anchor);
        self.animate(Screen::Game, Kind::Decode);
    }

    /// Tries a word in the gap on show. None gives up on it.
    fn fill_gap(&mut self, answer: Option<&str>) {
        let Some(play) = &mut self.play else { return };
        let Some(repair) = &mut play.repair else {
            return;
        };
        if repair.fix().is_some() {
            return;
        }
        let gap = &repair.file.gaps[repair.at];
        let fix = match answer {
            Some(answer) if gap.is_right(answer) => match repair.tried {
                false => Fix::Clean,
                true => Fix::Patched,
            },
            // A second try, with a hint. Among a few choices that would only be guessing.
            Some(_) if gap.choices.is_empty() && !repair.tried => {
                repair.tried = true;
                play.input.select_all();
                self.point(Screen::Game, Act::Answer, Goal::Focus);
                return;
            }
            _ => Fix::Lost,
        };
        repair.fixes.push(fix);
        play.input.clear();
        self.show_end(fix != Fix::Lost);
    }

    // ---- Trojan ----

    /// The learner calls the statement on show true or false.
    fn call_statement(&mut self, infected: bool) {
        let Some(hunt) = self.play.as_mut().and_then(|p| p.hunt.as_mut()) else {
            return;
        };
        if hunt.caught || hunt.find().is_some() {
            return;
        }
        let find = match (hunt.statements[hunt.at].infected, infected) {
            (true, true) => {
                hunt.caught = true;
                self.point(Screen::Game, Act::Answer, Goal::Focus);
                return;
            }
            (true, false) => Find::Missed,
            (false, true) => Find::FalseAlarm,
            (false, false) => Find::Cleared,
        };
        hunt.finds.push(find);
        self.show_end(find == Find::Cleared);
    }

    /// Tries to put the lie on show right. None gives up on it.
    fn mend_statement(&mut self, answer: Option<&str>) {
        let Some(play) = &mut self.play else { return };
        let Some(hunt) = &mut play.hunt else { return };
        if !hunt.caught || hunt.find().is_some() {
            return;
        }
        let lie = &hunt.statements[hunt.at].lie;
        let find = match answer {
            Some(answer) if lie.is_right(answer) => match hunt.tried {
                false => Find::Fixed,
                true => Find::Patched,
            },
            Some(_) if !hunt.tried => {
                hunt.tried = true;
                play.input.select_all();
                self.point(Screen::Game, Act::Answer, Goal::Focus);
                return;
            }
            _ => Find::Caught,
        };
        hunt.finds.push(find);
        play.input.clear();
        self.show_end(find != Find::Caught);
    }

    // ---- Uplink ----

    fn heard(&mut self, reply: Response) {
        let Some(play) = &mut self.play else { return };
        let (got, why, question) = match reply {
            Response::Garbled(why) => {
                play.refused = Some(why);
                self.back_to_box();
                return;
            }
            Response::Ask(got, why, question) => (got, why, Some(question)),
            Response::Done(got, why, debrief) => {
                play.debrief = Some(debrief);
                (got, why, None)
            }
        };
        if let Some(turn) = play.turns.last_mut() {
            turn.got = Some((got, why));
        }
        if let Some(question) = question {
            play.turns.push(Turn {
                question,
                ..Turn::default()
            });
            // Answers are short, so Enter sends them.
            play.input = TextInput::default();
            self.back_to_box();
            self.animate(Screen::Game, Kind::Decode);
            return;
        }
        let (home, score) = (play.home, signal(&play.turns));
        if let Some(debrief) = play.debrief.clone() {
            let mut lines = vec![format!(
                "Uplink, what Pip learnt from me: {}",
                debrief.read_back
            )];
            if !debrief.look_up.is_empty() {
                lines.push(format!("To read again: {}", debrief.look_up));
            }
            self.add_notes(home, &lines);
        }
        self.finish_game(score);
    }

    // ---- Firewall ----

    fn struck(&mut self, strike: Strike) {
        let Some(play) = &mut self.play else { return };
        let next = |attack| Layer {
            attack,
            defence: String::new(),
            ruling: None,
        };
        let rule = |play: &mut Play, ruling, why| {
            if let Some(layer) = play.layers.last_mut() {
                layer.ruling = Some((ruling, why));
            }
        };
        match strike {
            Strike::Refused(why) => play.refused = Some(why),
            Strike::First(attack) => {
                play.layers.push(next(attack));
                play.input.clear();
            }
            Strike::Next(ruling, why, attack) => {
                rule(play, ruling, why);
                play.layers.push(next(attack));
                play.input.clear();
            }
            Strike::Last(ruling, why, verdict) => {
                rule(play, ruling, why);
                let points = play.layers.iter().filter_map(|l| l.ruling.as_ref());
                let points = points.map(|(ruling, _)| match ruling {
                    Ruling::Held => 2,
                    Ruling::Cracked => 1,
                    Ruling::Broken => 0,
                });
                let score = percent(points.sum(), 2 * LAYERS);
                let (home, claim) = (play.home, play.claim.clone());
                self.note_verdict(home, &claim, &verdict);
                if let Some(play) = &mut self.play {
                    play.verdict = Some(verdict);
                }
                self.finish_game(score);
                return;
            }
        }
        self.back_to_box();
        self.animate(Screen::Game, Kind::Decode);
    }

    /// Adds what is left of a claim to the learner's notes.
    fn note_verdict(&mut self, home: Screen, claim: &str, verdict: &IceVerdict) {
        let mut lines = vec![format!("Firewall, on my claim: {claim}")];
        for (name, text) in verdict.parts() {
            lines.push(format!("{name}: {text}"));
        }
        self.add_notes(home, &lines);
    }

    /// Puts lines under the learner's own notes.
    fn add_notes(&mut self, home: Screen, lines: &[String]) {
        let side = self.side_mut(home);
        let before = side.notes.text();
        let gap = if before.trim().is_empty() { "" } else { "\n\n" };
        side.notes
            .set(&format!("{}{gap}{}", before.trim_end(), lines.join("\n")));
        self.unfold(home, Section::Notes);
    }

    // ---- The end ----

    /// Writes the score down. It decides when the next review is due.
    fn finish_game(&mut self, score: u8) {
        let Some(play) = &mut self.play else { return };
        play.score = Some(score);
        let (game, home) = (play.game, play.home);
        self.side_mut(home).reviews.push(Review {
            game,
            at: history::now(),
            score,
        });
        // There is nothing left to give away.
        self.unfold(home, Section::Main);
        self.keep(home);
        self.point(Screen::Game, Act::Leave, Goal::Anchor);
        let effect = if score >= PASS {
            Kind::Win
        } else {
            Kind::Decode
        };
        self.animate(Screen::Game, effect);
    }
}
