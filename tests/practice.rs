//! Stories 21 and 23: quick questions and worked examples, whatever Claude sends back.

mod common;

use datajack::claude::{Cancel, Claude, Problem};
use datajack::teach::{
    Check, Example, ExampleWriter, Explanation, Level, Question, Quizzer, Research, Step, Verdict,
};

fn claude(env: &[(&str, &str)]) -> Claude {
    let mut all = vec![("FAKE_CLAUDE", "write")];
    all.extend(env);
    Claude::with_program(common::fake_program(), &all)
}

fn read() -> Explanation {
    let step = |n: usize| Step {
        title: format!("Idea {n}"),
        text: format!("About {n}."),
    };
    Explanation {
        level: Level::Moderate,
        title: "A topic".into(),
        meaning: None,
        steps: vec![step(1), step(2)],
        has_example: true,
        research: Research::NoWeb,
    }
}

fn questions(env: &[(&str, &str)]) -> Result<Vec<Question>, Problem> {
    Quizzer::new(claude(env)).questions(&read(), &Cancel::default(), &mut |_| {})
}

fn check(answer: &str, env: &[(&str, &str)]) -> Check {
    let question = Question {
        text: "Why?".into(),
        answer: "Because.".into(),
        step: 0,
    };
    let quizzer = Quizzer::new(claude(env));
    quizzer
        .check(&read(), &question, answer, &Cancel::default(), &mut |_| {})
        .unwrap()
}

fn example(env: &[(&str, &str)]) -> Result<Option<Example>, Problem> {
    ExampleWriter::new(claude(env)).write(&read(), &Cancel::default(), &mut |_| {})
}

#[test]
fn there_are_always_three_to_five_questions() {
    assert_eq!(questions(&[]).unwrap().len(), 3);
    assert_eq!(questions(&[("FAKE_QUESTIONS", "8")]).unwrap().len(), 5);
    assert!(matches!(
        questions(&[("FAKE_QUESTIONS", "2")]),
        Err(Problem::Other(_))
    ));
}

#[test]
fn every_question_points_at_a_step_that_exists() {
    let steps: Vec<usize> = questions(&[]).unwrap().iter().map(|q| q.step).collect();
    assert_eq!(steps, [0, 1, 1]);
}

#[test]
fn a_right_answer_has_nothing_missed() {
    let c = check("right, more or less", &[]);
    assert_eq!((c.verdict, c.missed.as_str()), (Verdict::Right, ""));
    assert_eq!(c.right, "You knew this bit.");
}

#[test]
fn a_wrong_answer_always_comes_with_a_reason() {
    assert!(check("no idea", &[]).missed.contains("because"));
    let none = [("FAKE_REASONS", "none")];
    assert_eq!(check("no idea", &none).missed, "Because.");
    assert_eq!(check("partly", &none).missed, "Because.");
    assert_eq!(check("right", &none).right, "Because.");
}

#[test]
fn an_example_comes_whole_or_not_at_all() {
    let e = example(&[]).unwrap().unwrap();
    assert_eq!(e.steps.len(), 3);
    assert_eq!(
        (e.steps[0].done.as_str(), e.steps[0].why.as_str()),
        ("Did thing 1.", "Reason 1.")
    );
    assert_eq!(
        (e.yours.as_str(), e.answer.as_str()),
        ("The problem to try.", "The answer is 42.")
    );
    assert!(matches!(
        example(&[("FAKE_MOVES", "0")]),
        Err(Problem::Other(_))
    ));
}

#[test]
fn an_example_is_not_forced() {
    assert_eq!(example(&[("FAKE_NO_EXAMPLE", "1")]).unwrap(), None);
}
