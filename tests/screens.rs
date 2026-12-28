//! What the learner sees and can do, on a pretend screen.

mod common;

use common::Desk;
use ratatui::crossterm::event::{Event, KeyCode};

#[test]
fn a_topic_is_explained_under_its_name() {
    let mut d = Desk::new(&[("FAKE_DELAY", "200")]);
    d.sees("What do you want to learn about?");
    d.typed("test topic").press(KeyCode::Enter);
    d.sees("Claude is thinking").sees("Stop");
    d.wait()
        .sees("Test topic")
        .sees("One small idea")
        .sees_no("Stop");
}

#[test]
fn an_empty_topic_does_nothing() {
    let mut d = Desk::new(&[]);
    d.typed("   ").press(KeyCode::Enter);
    assert!(d.app.job.is_none());
}

#[test]
fn stopping_makes_way_for_a_different_topic() {
    let mut d = Desk::new(&[("FAKE_DELAY", "20000")]);
    d.typed("first").press(KeyCode::Enter).press(KeyCode::Esc);
    assert!(d.app.job.is_none());
    d.sees("first")
        .typed("second")
        .sees("second")
        .sees_no("first");
}

#[test]
fn a_problem_says_what_to_do_and_can_be_tried_again() {
    let mut d = Desk::new(&[("FAKE_CLAUDE", "limit")]);
    d.typed("anything").press(KeyCode::Enter).wait();
    d.sees("Something went wrong")
        .sees("limit of your Claude plan")
        .sees("Try again after that");
    d.press(KeyCode::Char('r'));
    assert!(d.app.job.is_some());
}

#[test]
fn a_long_explanation_scrolls_in_a_small_window() {
    let mut d = Desk::sized(&[("FAKE_WORDS", "190")], 50, 14);
    d.typed("x").press(KeyCode::Enter).wait();
    d.sees("Test topic").sees("█");
    for _ in 0..5 {
        d.press(KeyCode::PageDown);
        d.screen();
    }
    d.sees_no("Test topic").sees("quite easily.");
}

#[test]
fn pasting_goes_into_the_box() {
    let mut d = Desk::new(&[]);
    d.app.event(Event::Paste("black\nholes".into()));
    d.sees("black holes");
}

#[test]
fn quitting_does_not_leave_claude_running() {
    let mut d = Desk::new(&[("FAKE_DELAY", "20000")]);
    d.typed("x").press(KeyCode::Enter);
    std::thread::sleep(std::time::Duration::from_millis(200));
    let start = std::time::Instant::now();
    d.app.shut_down();
    assert!(start.elapsed() < std::time::Duration::from_secs(2));
}
