//! Stories 20, 22 and 24: steps, quick questions and worked examples on screen.

mod common;

use common::Desk;
use ratatui::crossterm::event::KeyCode;

/// A desk with a topic open at its first step.
fn reading(env: &[(&str, &str)]) -> Desk {
    let mut d = Desk::new(env);
    d.typed("topic").press(KeyCode::Enter).wait().sees("LEVEL1");
    d
}

/// The same, with the questions on screen.
fn answering(env: &[(&str, &str)]) -> Desk {
    let mut d = reading(env);
    d.press(KeyCode::Char('a')).press(KeyCode::Char('q')).wait();
    d.sees("Question number 1?");
    d
}

#[test]
fn one_step_shows_at_a_time_and_the_learner_moves_both_ways() {
    let mut d = reading(&[]);
    d.sees("Step 1 of 3")
        .sees("Alpha")
        .sees_no("Beta")
        .sees_no("Back");
    d.press(KeyCode::Enter)
        .sees("Step 2 of 3")
        .sees("Beta")
        .sees_no("Alpha");
    d.press(KeyCode::Right)
        .sees("Step 3 of 3")
        .sees("Gamma")
        .sees_no("Next step");
    d.press(KeyCode::Right).sees("Step 3 of 3");
    d.press(KeyCode::Left).sees("Step 2 of 3").sees("Beta");
}

#[test]
fn the_whole_explanation_can_be_read_at_once() {
    let mut d = reading(&[]);
    d.press(KeyCode::Char('a'))
        .sees("Alpha")
        .sees("Beta")
        .sees("Gamma")
        .sees_no("Step 1 of 3");
    d.press(KeyCode::Char('a'))
        .sees("Step 1 of 3")
        .sees_no("Gamma");
    // The choice stays for the next version.
    d.press(KeyCode::Char('a')).press(KeyCode::Char('d')).wait();
    d.sees("LEVEL2").sees("Gamma");
}

#[test]
fn another_version_starts_at_its_first_step() {
    let mut d = reading(&[]);
    d.press(KeyCode::Right)
        .press(KeyCode::Char('d'))
        .wait()
        .sees("LEVEL2")
        .sees("Step 1 of 3");
}

#[test]
fn practice_is_offered_at_the_end_of_a_topic() {
    let mut d = reading(&[]);
    d.sees_no("What next?")
        .press(KeyCode::Right)
        .press(KeyCode::Right);
    d.sees("What next?")
        .sees("Follow a worked example")
        .sees("Try quick questions");
}

#[test]
fn the_explanation_is_hidden_during_the_questions() {
    let mut d = answering(&[("FAKE_DELAY", "150")]);
    d.sees("Question 1 of 3")
        .sees_no("Alpha")
        .sees_no("small idea")
        .sees("Skip the questions");
    d.typed("right about it")
        .press(KeyCode::Enter)
        .sees("Checking your answer")
        .wait();
    d.sees("You got it")
        .sees("You knew this bit.")
        .sees("right about it")
        .sees_no("missed");
}

#[test]
fn every_answer_gets_its_reasons_and_the_end_says_what_to_read_again() {
    let mut d = answering(&[]);
    d.typed("right")
        .press(KeyCode::Enter)
        .wait()
        .press(KeyCode::Enter);
    d.sees("Question number 2?")
        .typed("partly")
        .press(KeyCode::Enter)
        .wait();
    d.sees("Partly there")
        .sees("What you got right")
        .sees("What you missed, and why");
    d.press(KeyCode::Enter)
        .sees("Question number 3?")
        .sees_no("partly");
    // Tab, Tab: past "Check my answer" to "I don't know".
    d.press(KeyCode::Tab)
        .press(KeyCode::Tab)
        .press(KeyCode::Enter);
    assert!(!d.app.busy(), "no need to ask Claude");
    d.sees("Not yet")
        .sees("Full answer 3.")
        .press(KeyCode::Enter);
    d.sees("1 of 3 fully right").sees("Ideas to read again");
    d.sees("Beta").sees("Gamma").sees_no("Alpha");
    d.press(KeyCode::Down)
        .press(KeyCode::Enter)
        .sees("Step 3 of 3")
        .sees("small idea");
}

#[test]
fn all_right_leaves_nothing_to_read_again() {
    let mut d = answering(&[]);
    for _ in 0..3 {
        d.typed("right")
            .press(KeyCode::Enter)
            .wait()
            .press(KeyCode::Enter);
    }
    d.sees("3 of 3 fully right")
        .sees("nothing you need to read again");
    d.press(KeyCode::Enter).sees("Alpha");
    d.press(KeyCode::Char('q')).sees("Question 1 of 3");
    assert!(!d.app.busy(), "the same questions are used again");
}

#[test]
fn questions_can_be_left_and_picked_up_again() {
    let mut d = answering(&[]);
    d.typed("right")
        .press(KeyCode::Enter)
        .wait()
        .press(KeyCode::Char('b'))
        .sees("Alpha");
    d.press(KeyCode::Char('q'))
        .sees("You got it")
        .press(KeyCode::Enter)
        .sees("Question 2 of 3");
    d.press(KeyCode::Esc).sees("Alpha");
}

#[test]
fn a_blank_answer_is_not_sent() {
    let mut d = answering(&[]);
    d.typed("  ").press(KeyCode::Enter);
    assert!(!d.app.busy());
    d.sees("Question 1 of 3");
}

#[test]
fn a_different_version_gets_its_own_questions() {
    let mut d = answering(&[]);
    d.press(KeyCode::Esc).press(KeyCode::Char('d')).wait();
    assert!(d.app.practice.quiz.is_none());
}

#[test]
fn a_problem_with_the_questions_can_be_tried_again() {
    let mut d = reading(&[("FAKE_QUESTIONS", "1")]);
    d.press(KeyCode::Char('a')).press(KeyCode::Char('q')).wait();
    d.sees("Something went wrong")
        .sees("►[r] Try again")
        .sees("Back to the explanation");
}

#[test]
fn stopping_a_check_keeps_the_answer() {
    let mut d = answering(&[("FAKE_DELAY", "400")]);
    d.typed("my words")
        .press(KeyCode::Enter)
        .press(KeyCode::Esc);
    d.sees("my words").sees("Check my answer");
}

#[test]
fn an_example_is_followed_step_by_step_and_then_tried() {
    let mut d = reading(&[]);
    d.press(KeyCode::Char('a')).press(KeyCode::Char('e')).wait();
    d.sees("The solved problem.")
        .sees("Step 1 of 3")
        .sees("Did thing 1.")
        .sees("Why: Reason 1.");
    d.sees_no("Did thing 2.").sees_no("The problem to try.");
    d.press(KeyCode::Enter)
        .sees("Did thing 2.")
        .press(KeyCode::Left)
        .sees_no("Did thing 2.");
    d.press(KeyCode::Right)
        .press(KeyCode::Right)
        .sees("Did thing 3.")
        .sees("Now you try one");
    d.press(KeyCode::Right)
        .sees("The problem to try.")
        .sees_no("42")
        .sees_no("Did thing 1.");

    d.typed("forty")
        .press(KeyCode::Tab)
        .press(KeyCode::Tab)
        .press(KeyCode::Enter);
    d.sees("Did thing 1.")
        .sees("Did thing 3.")
        .press(KeyCode::Enter);
    d.sees("forty").sees_no("42");
    d.typed(" two").press(KeyCode::Enter);
    d.sees("Compare")
        .sees("forty two")
        .sees("The answer is 42.")
        .sees("Do the same things.");
    d.press(KeyCode::Enter).sees("Alpha");
}

#[test]
fn a_topic_with_nothing_to_solve_has_no_example() {
    let mut d = reading(&[("FAKE_TOPIC", "history")]);
    d.press(KeyCode::Char('a'))
        .sees("Try quick questions")
        .sees_no("Follow a worked example");
    d.sees("nothing to solve")
        .press(KeyCode::Char('e'))
        .sees("Alpha");
    assert!(!d.app.busy());
}

#[test]
fn an_example_that_turns_out_not_to_suit_is_withdrawn() {
    let mut d = reading(&[("FAKE_NO_EXAMPLE", "1")]);
    d.press(KeyCode::Char('a')).press(KeyCode::Char('e')).wait();
    d.sees("does not suit a worked example")
        .sees("Alpha")
        .sees_no("Follow a worked example");
}

#[test]
fn a_new_topic_puts_the_old_practice_away() {
    let mut d = reading(&[("FAKE_DELAY", "300")]);
    d.press(KeyCode::Char('a'))
        .press(KeyCode::Char('q'))
        .press(KeyCode::F(1));
    d.press(KeyCode::Char('n'))
        .typed("other")
        .press(KeyCode::Enter)
        .wait();
    assert!(d.app.practice.quiz.is_none());
    d.sees("LEVEL1");
}

#[test]
fn practice_works_in_a_small_window() {
    let mut d = Desk::sized(&[], 40, 10);
    d.typed("topic").press(KeyCode::Enter).wait();
    d.press(KeyCode::Char('a')).press(KeyCode::Char('q')).wait();
    d.typed("partly")
        .press(KeyCode::Enter)
        .wait()
        .sees("Next question");
    d.press(KeyCode::Enter).sees("Question number 2?");
}
