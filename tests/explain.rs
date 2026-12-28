//! The rules an explanation must keep, whatever Claude sends back.

mod common;

use datajack::claude::{Cancel, Claude, Problem};
use datajack::teach::{Explainer, Explanation, count_words};

fn explain(env: &[(&str, &str)]) -> Result<Explanation, Problem> {
    let mut all = vec![("FAKE_CLAUDE", "write")];
    all.extend(env);
    Explainer::new(Claude::with_program(common::fake_program(), &all)).explain(
        "anything",
        &Cancel::default(),
        &mut |_| {},
    )
}

#[test]
fn a_short_answer_is_kept_and_tidied() {
    let e = explain(&[("FAKE_WORDS", "100")]).unwrap();
    assert_eq!(count_words(&e.text), 100);
    assert!(!e.text.contains('*'));
    assert_eq!(e.meaning, None);
}

#[test]
fn a_long_answer_is_written_again_shorter() {
    let e = explain(&[("FAKE_WORDS", "300"), ("FAKE_SHORTER", "150")]).unwrap();
    assert_eq!(count_words(&e.text), 150);
}

#[test]
fn an_answer_that_stays_long_is_cut_at_a_sentence() {
    let e = explain(&[("FAKE_WORDS", "300"), ("FAKE_SHORTER", "260")]).unwrap();
    assert_eq!(count_words(&e.text), 200);
    assert!(e.text.ends_with('.'));
}

#[test]
fn an_empty_answer_is_a_problem_not_a_blank_screen() {
    assert!(matches!(
        explain(&[("FAKE_WORDS", "0")]),
        Err(Problem::Other(_))
    ));
}
