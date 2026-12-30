//! Stories 26 and 27: the opening and the animations, and that they never get in the way.

mod common;

use std::time::{Duration, Instant};

use common::Desk;
use datajack::ui::{Act, Motion, Screen};
use ratatui::crossterm::event::{Event, KeyCode, KeyEvent, KeyModifiers};

fn moving(env: &[(&str, &str)]) -> Desk {
    let mut d = Desk::new(env);
    d.app.settings.motion = Motion::Full;
    d
}

/// Lets whatever is moving run its course.
fn settle(d: &mut Desk) {
    let start = Instant::now();
    while d.app.effect.is_some() || d.app.opening.is_some() {
        assert!(start.elapsed() < Duration::from_secs(4), "still moving");
        d.app.settle();
        std::thread::sleep(Duration::from_millis(5));
    }
}

#[test]
fn new_text_decodes_and_then_can_be_read() {
    let mut d = moving(&[]);
    d.typed("topic").press(KeyCode::Enter).wait();
    d.sees("TEST TOPIC").sees_no("LEVEL1 One small");
    settle(&mut d);
    d.sees("LEVEL1 One small idea");
}

#[test]
fn any_key_shows_all_the_text_at_once() {
    for key in [
        KeyCode::Enter,
        KeyCode::Char(' '),
        KeyCode::Tab,
        KeyCode::PageDown,
    ] {
        let mut d = moving(&[]);
        d.typed("topic")
            .press(KeyCode::Enter)
            .wait()
            .sees_no("LEVEL1 One small");
        // Enter does not also press the button the learner has not seen yet.
        d.press(key).sees("LEVEL1 One small idea");
        assert_eq!(d.app.practice.step, 0, "{key:?}");
    }
}

#[test]
fn nothing_typed_is_lost_while_something_moves() {
    let mut d = moving(&[]);
    d.press(KeyCode::F(4));
    d.press(KeyCode::F(1));
    d.screen();
    assert!(d.app.effect.is_some(), "a screen is sweeping in");
    d.typed("black holes");
    assert_eq!(d.app.topic.text(), "black holes");
    d.sees("black holes");
}

#[test]
fn going_deeper_dives_and_simpler_rises() {
    let mut d = moving(&[("FAKE_DELAY", "50")]);
    d.typed("topic")
        .press(KeyCode::Enter)
        .wait()
        .press(KeyCode::Tab)
        .screen();
    d.press(KeyCode::Char('d'));
    std::thread::sleep(Duration::from_millis(120));
    d.sees("▼ ▼ ▼  LEVEL 2: Moderate");
    settle(&mut d);
    d.wait().press(KeyCode::Tab).screen();
    d.press(KeyCode::Char('s'));
    std::thread::sleep(Duration::from_millis(120));
    d.sees("▲ ▲ ▲  LEVEL 1: Elementary");
    settle(&mut d);
    d.sees("LEVEL1 One small idea");
}

#[test]
fn a_right_answer_is_celebrated_and_a_wrong_one_is_not() {
    for (answer, sparks) in [("right", true), ("wrong", false)] {
        let mut d = moving(&[]);
        d.typed("topic").press(KeyCode::Enter).wait();
        d.press(KeyCode::Char('a')).press(KeyCode::Char('q')).wait();
        d.typed(answer).press(KeyCode::Enter).wait();
        std::thread::sleep(Duration::from_millis(150));
        assert_eq!(d.screen().contains('✦'), sparks, "{answer}");
    }
}

#[test]
fn the_bar_only_fills_up() {
    let mut d = Desk::new(&[("FAKE_DELAY", "4000")]);
    d.app.settings.motion = Motion::Full;
    d.typed("topic").press(KeyCode::Enter);
    let mut fullest = 0;
    // Longer than the 2.6 seconds that the old bar took to flash.
    for _ in 0..30 {
        std::thread::sleep(Duration::from_millis(100));
        let screen = d.screen();
        let line = screen.lines().find(|l| l.contains("·····"));
        let marks = line.expect("a bar").trim();
        let marks = marks.trim_matches(|c| matches!(c, ' ' | '┏' | '┃' | '│'));
        let full = marks.chars().take_while(|c| *c != '·').count();
        assert!(marks.chars().skip(full).all(|c| c == '·'), "{marks}");
        assert!(
            marks.chars().take(full).all(|c| "█▉▊▋▌▍▎▏".contains(c)),
            "{marks}"
        );
        assert!(full >= fullest, "it never goes back");
        fullest = full;
    }
    assert!(fullest > 5, "it fills: {fullest}");
}

#[test]
fn animation_can_be_turned_down_and_off_and_that_is_remembered() {
    let store = common::fresh_store();
    let open = || {
        let claude = datajack::claude::Claude::with_program(common::fake_program(), &[]);
        let mut d = Desk::new(&[]);
        d.app = datajack::ui::App::new(claude, datajack::ui::Colors::Full, store.clone());
        d
    };
    let mut d = open();
    assert_eq!(d.app.settings.motion, Motion::Full);
    // All the choices fit on the screen at once.
    d.press(KeyCode::F(4)).screen();
    d.app.effect = None;
    d.press(KeyCode::Char('m')).screen();
    d.app.effect = None;
    d.sees("Full (in use)").sees("Fable").sees("Elementary");
    d.app.run(Act::Motion(Motion::Less));
    d.app.focus = Act::Motion(Motion::Less);
    d.sees("Less (in use)");
    d.press(KeyCode::Down).press(KeyCode::Enter);
    d.sees("Off (in use)").sees("no opening screen");

    let mut d = open();
    assert_eq!(d.app.settings.motion, Motion::Off);
    d.app.open();
    assert!(d.app.opening.is_none(), "no opening either");
    d.press(KeyCode::F(4));
    assert!(
        d.app.effect.is_none() && d.app.next_frame().is_none(),
        "the screen lies still"
    );
    assert_eq!(d.app.screen, Screen::Settings);
}

#[test]
fn the_opening_checks_for_claude_and_is_over_in_three_seconds() {
    let mut d = moving(&[("FAKE_CLAUDE", "write")]);
    let start = Instant::now();
    d.app.check_claude();
    d.app.open();
    d.sees("Checking that Claude is ready")
        .wait()
        .sees("Claude is ready");
    settle(&mut d);
    assert!(start.elapsed() < Duration::from_secs(3));
    d.sees("What do you want to learn about?");
}

#[test]
fn any_key_skips_the_opening() {
    for key in [KeyCode::Enter, KeyCode::Esc, KeyCode::Char(' ')] {
        let mut d = moving(&[]);
        d.app.open();
        d.sees_no("What do you want to learn")
            .press(key)
            .sees("What do you want to learn");
    }
    // An eager learner's first letters are kept.
    let mut d = moving(&[]);
    d.app.open();
    d.typed("jazz").sees("jazz");
    d.app.open();
    d.app.event(Event::Key(KeyEvent::new(
        KeyCode::Char('q'),
        KeyModifiers::CONTROL,
    )));
    assert!(d.app.quit);
}

#[test]
fn the_opening_leads_to_the_setup_steps_when_claude_is_not_ready() {
    let mut d = moving(&[("FAKE_CLAUDE", "signed-out")]);
    d.app.check_claude();
    d.app.open();
    d.screen();
    d.wait()
        .sees("Claude needs setting up first")
        .press(KeyCode::Char(' '))
        .sees("not signed in");
}

#[test]
fn everything_that_moves_fits_any_window() {
    for (width, height) in [(24, 6), (40, 10), (71, 12), (200, 60)] {
        let mut d = Desk::sized(&[], width, height);
        d.app.settings.motion = Motion::Full;
        d.app.open();
        d.screen();
        d.press(KeyCode::Tab)
            .press(KeyCode::BackTab)
            .typed("topic")
            .press(KeyCode::Enter)
            .screen();
        d.wait().screen();
        d.press(KeyCode::Tab).press(KeyCode::Char('d')).screen();
        d.press(KeyCode::F(2)).screen();
    }
}
