//! The rules an explanation must keep, whatever Claude sends back.

mod common;

use datajack::claude::{Cancel, Claude, Problem};
use datajack::teach::{Explainer, Explanation, Level, Research};

fn explain(env: &[(&str, &str)]) -> Result<Explanation, Problem> {
    explain_at(Level::Elementary, env)
}

fn explain_at(level: Level, env: &[(&str, &str)]) -> Result<Explanation, Problem> {
    let mut all = vec![("FAKE_CLAUDE", "write")];
    all.extend(env);
    Explainer::new(Claude::with_program(common::fake_program(), &all)).explain(
        "anything",
        level,
        None,
        &Cancel::default(),
        &mut |_| {},
    )
}

#[test]
fn a_short_answer_is_kept_and_tidied() {
    let e = explain(&[("FAKE_WORDS", "100")]).unwrap();
    assert_eq!(e.words(), 104);
    assert!(!e.text().contains('*'));
    assert_eq!(e.meaning, None);
}

#[test]
fn a_long_answer_is_written_again_shorter() {
    let e = explain(&[("FAKE_WORDS", "300"), ("FAKE_SHORTER", "120")]).unwrap();
    assert_eq!(e.words(), 124);
}

#[test]
fn an_answer_that_stays_long_is_cut_at_a_sentence() {
    let e = explain(&[("FAKE_WORDS", "300"), ("FAKE_SHORTER", "260")]).unwrap();
    assert_eq!(e.words(), 143);
    assert!(e.text().ends_with('.'));
}

#[test]
fn an_empty_answer_is_a_problem_not_a_blank_screen() {
    assert!(matches!(
        explain(&[("FAKE_WORDS", "0")]),
        Err(Problem::Other(_))
    ));
}

#[test]
fn deeper_levels_have_more_room() {
    let long = [("FAKE_WORDS", "900"), ("FAKE_SHORTER", "900")];
    let words = Level::ALL.map(|l| explain_at(l, &long).unwrap().words());
    for (level, words) in Level::ALL.into_iter().zip(words) {
        // Cut at a sentence, so never over and never far under.
        assert!((level.max_words() - 11..=level.max_words()).contains(&words));
    }
}

#[test]
fn only_pages_that_really_opened_are_listed() {
    let research = explain(&[]).unwrap().research;
    let urls: Vec<&str> = research.pages().iter().map(|p| p.url.as_str()).collect();
    assert_eq!(urls, ["https://one.example/a", "https://two.example/b"]);
    assert_eq!(research.pages()[0].name, "The first page");
}

#[test]
fn an_answer_without_research_says_why() {
    assert_eq!(
        explain(&[("FAKE_WEB", "down")]).unwrap().research,
        Research::NoWeb
    );
    assert_eq!(
        explain(&[("FAKE_WEB", "empty")]).unwrap().research,
        Research::NothingFound
    );
}

#[test]
fn shortening_keeps_the_pages() {
    let e = explain(&[("FAKE_WORDS", "300")]).unwrap();
    assert_eq!(e.research.pages().len(), 2);
}

#[test]
fn the_steps_make_up_the_whole_explanation() {
    let e = explain(&[]).unwrap();
    let names: Vec<&str> = e.steps.iter().map(|s| s.title.as_str()).collect();
    assert_eq!(names, ["Alpha", "Beta", "Gamma"]);
    assert_eq!(e.text().matches("One small idea").count(), 12);
    assert!(e.steps.iter().all(|s| !s.text.is_empty()));
}

#[test]
fn a_topic_says_whether_it_suits_a_worked_example() {
    assert!(explain(&[]).unwrap().has_example);
    assert!(!explain(&[("FAKE_TOPIC", "history")]).unwrap().has_example);
}
