//! Stories 13 and 15: summing up books, with a stand-in for Claude.

mod common;

use datajack::books::{MadeFrom, Summariser, Summary, Trouble};
use datajack::claude::{Cancel, Claude, Problem, Progress};
use datajack::teach::count_words;

fn summariser(env: &[(&str, &str)]) -> Summariser {
    let mut all = vec![("FAKE_CLAUDE", "write")];
    all.extend(env);
    Summariser::new(Claude::with_program(common::fake_program(), &all))
}

fn sum_up(text: &str, env: &[(&str, &str)]) -> (Result<Summary, Trouble>, Vec<Progress>) {
    let mut news = Vec::new();
    let result = summariser(env).from_text(
        "A Book",
        Some("Someone"),
        text,
        MadeFrom::Library,
        &Cancel::default(),
        &mut |p| news.push(p),
    );
    (result, news)
}

fn long_book() -> String {
    (0..40_000).map(|i| format!("w{i} ")).collect()
}

#[test]
fn a_short_book_is_read_in_one_go() {
    let (summary, news) = sum_up("Once upon a time. The end.", &[]);
    let summary = summary.unwrap();
    assert!(summary.overview.contains("Once upon a time. The end."));
    assert_eq!(summary.ideas.len(), 2);
    assert_eq!(summary.made_from, MadeFrom::Library);
    assert_eq!(news, [Progress::Writing]);
}

#[test]
fn a_long_book_is_read_from_start_to_end() {
    let (summary, news) = sum_up(&long_book(), &[]);
    let overview = summary.unwrap().overview;
    // Every part has notes, and each part starts where the one before it stopped.
    let numbers: Vec<usize> = overview
        .split(|c: char| !c.is_alphanumeric())
        .filter_map(|w| w.strip_prefix('w')?.parse().ok())
        .collect();
    assert_eq!(numbers.first(), Some(&0));
    assert_eq!(numbers.last(), Some(&39_999));
    assert!(numbers.len() >= 6);
    assert!(
        numbers[1..numbers.len() - 1]
            .chunks(2)
            .all(|c| c[1] == c[0] + 1),
        "{numbers:?}"
    );
    let parts = numbers.len() / 2;
    assert_eq!(news.first(), Some(&Progress::Reading(0, parts)));
    assert!(news.contains(&Progress::Reading(parts, parts)));
}

#[test]
fn a_part_that_cannot_be_read_is_a_problem_not_a_gap() {
    let (summary, _) = sum_up(&long_book(), &[("FAKE_BAD_PART", "w39999")]);
    assert!(
        matches!(summary, Err(Trouble::Claude(Problem::Other(_)))),
        "{summary:?}"
    );
}

#[test]
fn a_long_read_can_be_stopped() {
    let cancel = Cancel::default();
    cancel.cancel();
    let book = long_book();
    let result = summariser(&[]).from_text("x", None, &book, MadeFrom::File, &cancel, &mut |_| {});
    assert_eq!(result, Err(Trouble::Claude(Problem::Stopped)));
}

#[test]
fn a_summary_from_the_web_keeps_the_pages_that_opened() {
    let web = |env| summariser(env).from_web("known book", "", &Cancel::default(), &mut |_| {});
    let summary = web(&[]).unwrap();
    assert_eq!(
        (summary.title.as_str(), summary.author.as_deref()),
        ("Known Book", Some("A. Writer"))
    );
    let MadeFrom::Web(pages) = summary.made_from else {
        panic!("{:?}", summary.made_from)
    };
    assert_eq!(pages.len(), 1);
    assert_eq!(pages[0].name, "The first page");

    assert_eq!(web(&[("FAKE_WEB", "thin")]), Err(Trouble::TooLittle));
    assert_eq!(
        web(&[("FAKE_WEB", "empty")]),
        Err(Trouble::TooLittle),
        "no pages, whatever it says"
    );
    assert_eq!(web(&[("FAKE_WEB", "down")]), Err(Trouble::NoWeb));
}

#[test]
fn a_quick_summary_says_it_came_from_memory_or_that_the_book_is_not_known() {
    let quick = |env| summariser(env).from_memory("A Book", "Someone", &Cancel::default());
    let summary = quick(&[]).unwrap();
    assert_eq!(summary.made_from, MadeFrom::Memory);
    assert_eq!(summary.overview, "As I remember it.");
    assert_eq!(
        quick(&[("FAKE_UNKNOWN_BOOK", "1")]),
        Err(Trouble::NotRemembered)
    );
}

#[test]
fn the_overview_takes_under_five_minutes() {
    let text = "One two three four five six seven eight nine ten. ".repeat(300);
    let (summary, _) = sum_up(&text, &[]);
    assert!(count_words(&summary.unwrap().overview) <= 500);
}

#[test]
fn a_limit_on_words_covers_the_overview_and_the_ideas() {
    let claude = Claude::with_program(common::fake_program(), &[("FAKE_CLAUDE", "write")]);
    claude.limit_words(Some(60));
    let text = "A short sentence of six words. ".repeat(60);
    let summary = Summariser::new(claude)
        .from_text(
            "A Book",
            None,
            &text,
            MadeFrom::File,
            &Cancel::default(),
            &mut |_| {},
        )
        .unwrap();
    let ideas = summary
        .ideas
        .iter()
        .map(|i| count_words(&i.idea) + count_words(&i.detail));
    let words = count_words(&summary.overview) + ideas.sum::<usize>();
    assert!(words <= 60, "{words}");
    assert!(!summary.ideas.is_empty());
}
