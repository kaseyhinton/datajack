//! Notes, follow-up questions, past sessions, the choice of model, and marking text to copy.

mod common;

use std::sync::Mutex;
use std::time::Duration;

use common::{Desk, fake_program, fresh_store, library};
use datajack::claude::{Claude, Writer};
use datajack::settings::Store;
use datajack::ui::{Act, App, Colors, Motion, Screen, Section};
use ratatui::crossterm::event::{
    Event, KeyCode, KeyEvent, KeyModifiers, MouseButton, MouseEvent, MouseEventKind,
};

/// Opens the app on a learner's own files, as if it was started again.
fn open(store: &Store, env: &[(&str, &str)]) -> Desk {
    let mut all = vec![("FAKE_CLAUDE", "write")];
    all.extend(env);
    let mut d = Desk::sized(&[], 100, 60);
    d.app = App::new(
        Claude::with_program(fake_program(), &all),
        Colors::Full,
        store.clone(),
    );
    d.app.clipboard = |_| Ok(());
    d.app.settings.motion = Motion::Off;
    d.app.settings.level = datajack::teach::Level::Elementary;
    d.app.books.shelves = library();
    d
}

fn reading(env: &[(&str, &str)]) -> Desk {
    let mut d = open(&fresh_store(), env);
    d.typed("topic").press(KeyCode::Enter).wait().sees("LEVEL1");
    d
}

fn ctrl(d: &mut Desk, c: char) {
    let key = KeyEvent::new(KeyCode::Char(c), KeyModifiers::CONTROL);
    d.app.event(Event::Key(key));
}

fn mouse(d: &mut Desk, kind: MouseEventKind, (column, row): (u16, u16)) {
    d.app.event(Event::Mouse(MouseEvent {
        kind,
        column,
        row,
        modifiers: KeyModifiers::NONE,
    }));
}

/// Where some text starts on the screen.
fn find(d: &mut Desk, text: &str) -> (u16, u16) {
    let screen = d.screen();
    let (y, line) = screen
        .lines()
        .enumerate()
        .find(|(_, l)| l.contains(text))
        .unwrap_or_else(|| panic!("no {text:?} on:\n{screen}"));
    let x = line[..line.find(text).unwrap()].chars().count();
    (x as u16, y as u16)
}

fn drag(d: &mut Desk, from: (u16, u16), to: (u16, u16)) {
    mouse(d, MouseEventKind::Down(MouseButton::Left), from);
    mouse(d, MouseEventKind::Drag(MouseButton::Left), to);
    mouse(d, MouseEventKind::Up(MouseButton::Left), to);
}

#[test]
fn marking_text_copies_the_words_and_nothing_around_them() {
    static COPIED: Mutex<String> = Mutex::new(String::new());
    let mut d = reading(&[]);
    d.app.clipboard = |text| {
        *COPIED.lock().unwrap() = text.into();
        Ok(())
    };
    // From the far left margin to the far right one: the whole step.
    let (_, top) = find(&mut d, "Alpha");
    let (_, buttons) = find(&mut d, "Next step");
    drag(&mut d, (0, top), (99, buttons - 2));
    let sentence = "One small idea fits into ten plain words quite easily.";
    let step = format!("Alpha\n\nLEVEL1 {}", [sentence; 4].join(" "));
    assert_eq!(*COPIED.lock().unwrap(), step);
    d.sees("Copied to the clipboard.");

    // The buttons and the edges of cards are left out.
    let (_, card) = find(&mut d, "Where this came from");
    drag(&mut d, (0, buttons), (99, card + 3));
    assert_eq!(*COPIED.lock().unwrap(), "Where this came from\n2 web pages");

    // Part of a line, marked backwards.
    let (x, y) = find(&mut d, "small idea");
    drag(&mut d, (x + 9, y), (x, y));
    assert_eq!(*COPIED.lock().unwrap(), "small idea");

    // With something marked, Ctrl+C copies. Without, it still quits.
    COPIED.lock().unwrap().clear();
    ctrl(&mut d, 'c');
    assert_eq!(*COPIED.lock().unwrap(), "small idea");
    assert!(!d.app.quit);
    d.press(KeyCode::Esc);
    ctrl(&mut d, 'c');
    assert!(d.app.quit);
}

#[test]
fn a_click_copies_nothing_and_the_wheel_scrolls() {
    let mut d = Desk::sized(&[], 60, 16);
    d.app.clipboard = |_| panic!("nothing was marked");
    d.typed("topic").press(KeyCode::Enter).wait().screen();
    drag(&mut d, (10, 6), (10, 6));
    let before = d.app.scroll;
    mouse(&mut d, MouseEventKind::ScrollDown, (10, 6));
    d.screen();
    assert_eq!(d.app.scroll, before + 3);
    assert!(
        !d.app.event(Event::Mouse(MouseEvent {
            kind: MouseEventKind::Moved,
            column: 1,
            row: 1,
            modifiers: KeyModifiers::NONE,
        })),
        "passing over changes nothing"
    );
}

#[test]
fn nothing_moves_while_the_learner_reads() {
    let mut d = reading(&[]);
    d.app.settings.motion = Motion::Full;
    let first = d.screen();
    assert!(d.app.next_frame().is_none(), "no reason to draw again");
    std::thread::sleep(Duration::from_millis(700));
    assert_eq!(d.screen(), first);
}

#[test]
fn a_topic_comes_back_with_everything_the_learner_did() {
    let store = fresh_store();
    let mut d = open(&store, &[]);
    d.press(KeyCode::F(3)).sees("Nothing here yet");
    d.press(KeyCode::F(1)).typed("first").press(KeyCode::Enter);
    d.wait().press(KeyCode::Char('d')).wait().sees("LEVEL2");
    d.press(KeyCode::Right).sees("Step 2 of 3");
    d.typed("kwhy so").press(KeyCode::Enter).wait();
    d.sees("Reply to: why so.").press(KeyCode::Esc);
    // Letters in the notes are only letters, and Enter starts a new line.
    d.typed("onotes with qd")
        .press(KeyCode::Enter)
        .typed("second line");
    assert_eq!(
        d.app.side(Screen::Learn).notes.text(),
        "notes with qd\nsecond line"
    );
    d.app.shut_down();

    let mut d = open(&store, &[]);
    d.sees_no("LEVEL2").press(KeyCode::F(3));
    d.sees("► Test topic")
        .sees("Topic, level 2, 1 follow-up, with notes, just now");
    d.press(KeyCode::Enter);
    assert!(!d.app.busy(), "nothing is asked again");
    d.sees("Level 2 of 5")
        .sees("Step 2 of 3")
        .sees("[+] why so")
        .sees("notes with qd")
        .sees("second line");
    d.press(KeyCode::Char('s'));
    assert!(!d.app.busy(), "the simpler version was kept too");
    d.sees("LEVEL1");
}

#[test]
fn a_book_comes_back_too_and_a_full_read_keeps_its_notes() {
    let store = fresh_store();
    let mut d = open(&store, &[]);
    d.press(KeyCode::F(2))
        .typed("only one")
        .press(KeyCode::Enter);
    d.wait()
        .press(KeyCode::Enter)
        .wait()
        .sees("As I remember it.");
    d.press(KeyCode::Tab)
        .typed("omy thoughts")
        .press(KeyCode::Esc);
    d.app.shut_down();

    let mut d = open(&store, &[]);
    d.press(KeyCode::F(3))
        .sees("Book by Ann Lone, with notes")
        .press(KeyCode::Enter)
        .sees("As I remember it.")
        .sees("my thoughts");
    d.press(KeyCode::Tab)
        .sees("►[ Read the whole book ]")
        .press(KeyCode::Enter)
        .wait();
    d.sees("The only story.").sees("my thoughts");
    d.press(KeyCode::F(3));
    assert_eq!(d.app.past.len(), 1, "it is still one session");
}

#[test]
fn another_topic_starts_clean_and_both_are_kept() {
    let mut d = reading(&[]);
    d.typed("ofor the first").press(KeyCode::Esc);
    d.typed("nsecond").press(KeyCode::Enter).wait();
    d.sees_no("for the first").press(KeyCode::F(3));
    assert_eq!(d.app.past.len(), 2);
    d.press(KeyCode::Down)
        .press(KeyCode::Enter)
        .sees("for the first");
}

#[test]
fn notes_are_saved_when_the_learner_pauses() {
    let store = fresh_store();
    let mut d = open(&store, &[]);
    d.typed("x").press(KeyCode::Enter).wait().typed("okeep me");
    let saved = || {
        let history = datajack::history::History::new(store.sessions());
        history.list()[0].notes.clone()
    };
    d.app.settle();
    assert_eq!(saved(), "", "not at every key");
    std::thread::sleep(Duration::from_millis(1100));
    d.app.settle();
    assert_eq!(saved(), "keep me");
}

#[test]
fn removing_a_session_takes_two_presses() {
    let mut d = reading(&[]);
    d.press(KeyCode::F(3)).press(KeyCode::Delete);
    d.sees("Press Delete again to remove \"Test topic\"");
    // Any other key calls it off.
    d.press(KeyCode::Tab)
        .press(KeyCode::BackTab)
        .press(KeyCode::Delete);
    d.sees("Press Delete again").sees("► Test topic");
    d.press(KeyCode::Delete).sees("Nothing here yet");
}

#[test]
fn follow_ups_know_what_was_asked_before() {
    let mut d = reading(&[]);
    d.typed("kone").press(KeyCode::Enter).wait();
    d.sees("Asked before: 0").sees("No web page was opened");
    d.typed("search the web").press(KeyCode::Enter).wait();
    d.sees("Reply to: search the web. Asked before: 1")
        .sees("[3] Page two");
}

#[test]
fn an_answer_does_not_interrupt_someone_writing_notes() {
    let mut d = reading(&[("FAKE_DELAY", "300")]);
    d.typed("kwhy").press(KeyCode::Enter);
    d.sees("Thinking about your question").sees("[ Stop ]");
    d.press(KeyCode::BackTab)
        .press(KeyCode::Char('o'))
        .typed("half a tho")
        .wait();
    d.typed("ught")
        .sees("half a thought")
        .sees("Reply to: why.");
}

#[test]
fn asking_folds_away_what_was_read_before() {
    let mut d = reading(&[("FAKE_DELAY", "300")]);
    d.sees("[-] TEST TOPIC").typed("kone").press(KeyCode::Enter);
    d.sees("[+] TEST TOPIC")
        .sees("Level 1 of 5: Elementary, 3 steps")
        .sees_no("LEVEL1");
    d.wait().sees("[-] one").sees("Reply to: one.");
    d.typed("two").press(KeyCode::Enter).wait();
    d.sees("[+] one")
        .sees_no("Reply to: one.")
        .sees("[-] two")
        .sees("Reply to: two.");

    // Out of the question box, c folds the newest answer, not the explanation.
    d.press(KeyCode::Esc).press(KeyCode::Char('c'));
    d.sees("►[+] two").sees("[+] TEST TOPIC").sees("[+] one");
    d.press(KeyCode::Char('c')).sees("[-] two");
    // Then whichever section the learner moves to.
    d.press(KeyCode::BackTab).press(KeyCode::Char('c'));
    d.sees("►[-] one").sees("Reply to: one.").sees("[-] two");
    d.press(KeyCode::BackTab).press(KeyCode::Char('c'));
    d.sees("[-] TEST TOPIC").sees("LEVEL1").sees("[-] one");
}

#[test]
fn c_folds_what_is_in_sight_after_scrolling_away() {
    let mut d = Desk::sized(&[("FAKE_WORDS", "190")], 60, 20);
    d.typed("topic").press(KeyCode::Enter).wait().screen();
    d.press(KeyCode::Char('a')).screen();
    d.typed("kwhy").press(KeyCode::Enter).wait().screen();
    d.press(KeyCode::Esc).press(KeyCode::BackTab).screen();
    // Open the long explanation above, then scroll down from it to the answer.
    while d.app.focus != Act::Fold(Section::Main) {
        d.press(KeyCode::BackTab).screen();
    }
    d.press(KeyCode::Char('c')).screen();
    assert!(!d.app.is_folded(Screen::Learn, Section::Main));
    for _ in 0..9 {
        d.press(KeyCode::PageDown).screen();
    }
    for _ in 0..40 {
        if d.screen()
            .lines()
            .nth(10)
            .unwrap()
            .contains("Reply to: why")
        {
            break;
        }
        d.press(KeyCode::Up);
    }
    d.sees("Reply to: why").press(KeyCode::Char('c'));
    assert!(d.app.is_folded(Screen::Learn, Section::FollowUp(0)));
    assert!(!d.app.is_folded(Screen::Learn, Section::Main));
}

#[test]
fn a_compacted_topic_comes_back_as_only_its_short_summary() {
    let store = fresh_store();
    let mut d = open(&store, &[]);
    d.typed("topic").press(KeyCode::Enter).wait();
    d.typed("kone").press(KeyCode::Enter).wait();
    d.typed("two").press(KeyCode::Enter).wait();
    d.sees_no("Covers 2 answers.").press(KeyCode::Esc);
    d.press(KeyCode::Char('m')).sees("Boiling it down");
    d.wait()
        .sees("■ The main point.")
        .sees("■ Covers 2 answers.");
    d.sees("Short summary. Level 1 of 5: Elementary")
        .sees_no("Reply to:")
        .sees_no("Ask a follow-up");
    d.app.shut_down();

    let mut d = open(&store, &[]);
    d.press(KeyCode::F(3))
        .sees("2 follow-ups, compacted, just now");
    d.press(KeyCode::Enter);
    d.sees("■ The main point.")
        .sees_no("Reply to:")
        .sees_no("LEVEL1");
    assert!(!d.app.busy(), "nothing is asked again");
    // Everything is still there, and switching back asks nothing.
    d.press(KeyCode::Char('m')).sees("LEVEL1").sees("[+] one");
    d.press(KeyCode::Char('m')).sees("■ The main point.");
    assert!(!d.app.busy());

    // A new question makes the short summary out of date.
    d.press(KeyCode::Char('m'))
        .typed("kthree")
        .press(KeyCode::Enter);
    d.wait().sees("Make a short summary");
    d.press(KeyCode::F(3)).sees("3 follow-ups, just now");
}

#[test]
fn a_book_can_be_compacted_too_and_its_notes_stay_in_sight() {
    let store = fresh_store();
    let mut d = open(&store, &[]);
    d.press(KeyCode::F(2))
        .typed("only one")
        .press(KeyCode::Enter);
    d.wait().press(KeyCode::Enter).wait();
    d.typed("omy thoughts").press(KeyCode::Esc);
    d.press(KeyCode::Char('m')).wait();
    d.sees("■ The main point.")
        .sees("From Claude's memory, not checked")
        .sees("my thoughts")
        .sees_no("As I remember it.");
    d.press(KeyCode::Char('m')).sees("As I remember it.");
}

#[test]
fn compacting_can_be_stopped_and_can_fail_without_losing_anything() {
    let mode = std::env::temp_dir().join(format!("datajack-compact-{}", std::process::id()));
    std::fs::write(&mode, "write").unwrap();
    let env = format!("@{}", mode.display());
    let mut d = open(&fresh_store(), &[("FAKE_CLAUDE", &env)]);
    d.typed("x").press(KeyCode::Enter).wait();
    std::fs::write(&mode, "slow").unwrap();
    d.press(KeyCode::Char('m')).sees("Boiling it down");
    d.press(KeyCode::Esc);
    assert!(!d.app.busy());
    d.sees("LEVEL1").sees_no("┃ Short summary");
    std::fs::write(&mode, "limit").unwrap();
    d.press(KeyCode::Char('m')).wait();
    d.sees("limit of your Claude plan").sees("LEVEL1");
    std::fs::remove_file(mode).unwrap();
}

#[test]
fn a_saved_topic_still_belongs_to_the_list_it_was_opened_from() {
    let mut d = reading(&[]);
    d.typed("nsecond").press(KeyCode::Enter).wait();
    d.sees("[Learn]").press(KeyCode::F(3));
    let read = d.app.past[1].id.clone();
    d.press(KeyCode::Down).press(KeyCode::Enter);
    d.sees("LEVEL1").sees("[Saved]").sees("Esc saved list");
    // Quick questions are part of it.
    d.press(KeyCode::Right).press(KeyCode::Right);
    d.press(KeyCode::Char('q')).wait().sees("[Saved]");
    assert_eq!(d.app.screen, Screen::Quiz);
    d.press(KeyCode::Esc).sees("[Saved]").sees("Step 3 of 3");
    // Esc goes to the menu, on Saved, with the list below.
    d.press(KeyCode::Esc)
        .sees("►Saved")
        .sees("Pick up where you left off");
    d.press(KeyCode::Down);
    let Act::Past(at) = d.app.focus else {
        panic!("not on the list: {:?}", d.app.focus)
    };
    assert_eq!(d.app.past[at].id, read, "at the one just read");
    // Choosing Learn in the menu, or a new topic, leaves the list behind.
    d.press(KeyCode::Enter).sees("[Saved]");
    d.press(KeyCode::F(1)).sees("[Learn]").sees("TEST TOPIC");
    d.press(KeyCode::Esc).sees("►Learn");
}

#[test]
fn the_learner_can_limit_the_words_in_every_answer() {
    let store = fresh_store();
    let mut d = open(&store, &[("FAKE_WORDS", "190"), ("FAKE_SHORTER", "190")]);
    d.press(KeyCode::F(4))
        .press(KeyCode::Char('m'))
        .sees("The level decides.");
    while d.app.focus != Act::Words {
        d.press(KeyCode::Down);
    }
    d.typed("8").sees("Type a number from 50 to 1000");
    assert_eq!(
        d.app.settings.most_words, None,
        "half a number changes nothing"
    );
    d.typed("0").sees("In use: at most 80 words.");
    d.press(KeyCode::F(1))
        .typed("x")
        .press(KeyCode::Enter)
        .wait();
    let words = d.app.explanation().unwrap().words();
    assert!((40..=80).contains(&words), "{words}");

    let mut d = open(&store, &[]);
    d.press(KeyCode::F(4)).sees("at most 80 words");
    d.press(KeyCode::Char('m'));
    while d.app.focus != Act::Words {
        d.press(KeyCode::Down);
    }
    d.press(KeyCode::Backspace).press(KeyCode::Backspace);
    d.sees("The level decides.");
    assert_eq!(d.app.settings.most_words, None);
}

#[test]
fn folded_notes_show_their_first_line_and_open_with_their_letter() {
    let mut d = reading(&[]);
    d.typed("ofirst line").press(KeyCode::Enter).typed("second");
    d.press(KeyCode::BackTab).press(KeyCode::Enter);
    d.sees("[+] Your notes")
        .sees("first line")
        .sees_no("second");
    d.typed("o!").sees("[-] Your notes").sees("second!");
}

#[test]
fn a_bar_shows_that_a_follow_up_is_being_answered() {
    let mut d = reading(&[("FAKE_DELAY", "900")]);
    d.app.settings.motion = Motion::Full;
    d.typed("kwhy").press(KeyCode::Enter);
    std::thread::sleep(Duration::from_millis(400));
    d.sees("> Thinking about your question...")
        .sees("Esc stop")
        .sees("·····")
        .sees("█");
    assert!(d.app.next_frame().is_some(), "it moves");
    d.wait().sees_no("·····").sees("Reply to: why.");
}

#[test]
fn a_click_presses_what_is_under_it() {
    let mut d = reading(&[]);
    let click = |d: &mut Desk, text: &str| {
        let at = find(d, text);
        drag(d, at, at);
    };
    click(&mut d, "Next step");
    d.sees("Step 2 of 3");
    click(&mut d, "TEST TOPIC");
    d.sees("[+] TEST TOPIC");
    click(&mut d, "Saved");
    assert_eq!(d.app.screen, Screen::Saved);
    click(&mut d, "Learn");
    assert_eq!(d.app.screen, Screen::Learn);
    // A click in a text box only moves there. One on nothing does nothing.
    click(&mut d, "Such as: why");
    assert_eq!(d.app.focus, Act::FollowUp);
    drag(&mut d, (0, 5), (0, 5));
    assert_eq!(d.app.focus, Act::FollowUp);
    assert!(!d.app.busy());
}

#[test]
fn an_unanswered_question_is_not_lost() {
    let mode = std::env::temp_dir().join(format!("datajack-ask-{}", std::process::id()));
    std::fs::write(&mode, "write").unwrap();
    let mut d = open(
        &fresh_store(),
        &[("FAKE_CLAUDE", &format!("@{}", mode.display()))],
    );
    d.typed("x").press(KeyCode::Enter).wait();
    std::fs::write(&mode, "limit").unwrap();
    d.typed("kwhy").press(KeyCode::Enter).wait();
    d.sees("limit of your Claude plan").sees("┃ why");
    std::fs::write(&mode, "slow").unwrap();
    d.press(KeyCode::Enter).press(KeyCode::Esc);
    assert!(!d.app.busy(), "Esc stops it");
    d.sees("┃ why").sees_no("limit of your");
    std::fs::remove_file(mode).unwrap();
}

#[test]
fn the_chosen_model_writes_and_is_remembered() {
    let store = fresh_store();
    let mut d = open(&store, &[]);
    d.press(KeyCode::F(4)).press(KeyCode::Char('m'));
    d.sees("Sonnet (in use)");
    // Down from "More settings": Haiku, Sonnet, Opus.
    for _ in 0..3 {
        d.press(KeyCode::Down);
    }
    d.press(KeyCode::Enter)
        .sees("Opus (in use)")
        .sees("Opus writes for you from now on.");
    d.press(KeyCode::F(1))
        .typed("x")
        .press(KeyCode::Enter)
        .wait();
    d.typed("kwho")
        .press(KeyCode::Enter)
        .wait()
        .sees("By opus.");

    let mut d = open(&store, &[]);
    assert_eq!(d.app.settings.writer, Writer::Opus);
    d.typed("x").press(KeyCode::Enter).wait();
    d.typed("kwho")
        .press(KeyCode::Enter)
        .wait()
        .sees("By opus.");
}

#[test]
fn long_notes_follow_the_cursor_in_a_small_window() {
    let mut d = Desk::sized(&[], 40, 12);
    d.typed("x").press(KeyCode::Enter).wait().typed("o");
    for n in 0..30 {
        d.typed(&format!("line {n}")).press(KeyCode::Enter);
    }
    d.typed("the end").sees("the end").sees_no("line 3 ");
    for _ in 0..30 {
        d.press(KeyCode::Up);
    }
    d.sees("line 0").sees_no("the end");
}
