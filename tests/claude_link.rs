//! Story 2: the link to Claude, against recordings of the real program and a stand-in.

mod common;

use std::time::{Duration, Instant};

use common::fake;
use datajack::claude::{Cancel, Claude, Problem, Progress, Request, Status, Stream};
use serde_json::{Value, json};

fn replay(recording: &str) -> (Stream, Vec<Progress>) {
    let mut stream = Stream::default();
    let news = recording.lines().filter_map(|l| stream.feed(l)).collect();
    (stream, news)
}

#[test]
fn reads_a_plain_answer() {
    let (stream, news) = replay(include_str!("streams/plain.jsonl"));
    assert_eq!(news, []);
    let reply = stream.finish("").unwrap();
    assert!(reply.text.contains("rainbow"));
    assert!(reply.opened.is_empty());
}

#[test]
fn reads_research_with_the_pages_that_opened() {
    let (stream, news) = replay(include_str!("streams/research.jsonl"));
    assert!(
        news.iter()
            .any(|n| matches!(n, Progress::Searching(w) if w.contains("Webb")))
    );
    assert!(
        news.iter()
            .any(|n| matches!(n, Progress::Opening(u) if u.contains("unian")))
    );
    assert_eq!(news.last(), Some(&Progress::Writing));
    let reply = stream.finish("").unwrap();
    assert_eq!(reply.searches, 1);
    assert_eq!(reply.web_failures, 0);
    assert_eq!(reply.opened.len(), 2);
    // The name comes from the page's own title, not from Claude.
    assert!(
        reply.opened[1].name.contains("first-ever moons"),
        "{:?}",
        reply.opened
    );
    assert!(
        reply.data.unwrap()["text"]
            .as_str()
            .unwrap()
            .contains("Little Red Dot")
    );
}

#[test]
fn a_page_that_failed_does_not_count_as_opened() {
    let reply = replay(include_str!("streams/page-failed.jsonl"))
        .0
        .finish("")
        .unwrap();
    assert_eq!(reply.web_failures, 1);
    assert_eq!(reply.opened.len(), 1);
    assert!(reply.opened[0].url.contains("gutenberg.org"));
}

#[test]
fn a_page_that_answers_with_an_error_code_does_not_count_as_opened() {
    let mut s = Stream::default();
    s.feed(
        &json!({"type":"assistant","message":{"content":[
        {"type":"tool_use","id":"a","name":"WebFetch","input":{"url":"https://example.com/x"}}]}})
        .to_string(),
    );
    s.feed(
        &json!({"type":"user","tool_use_result":{"code":404},"message":{"content":[
        {"type":"tool_result","tool_use_id":"a","content":"Not found"}]}})
        .to_string(),
    );
    s.feed(r#"{"type":"result","subtype":"success","is_error":false,"result":"ok"}"#);
    let reply = s.finish("").unwrap();
    assert!(reply.opened.is_empty());
    assert_eq!(reply.web_failures, 1);
}

#[test]
fn notices_a_missing_sign_in() {
    let (stream, _) = replay(include_str!("streams/signed-out.jsonl"));
    assert_eq!(stream.finish(""), Err(Problem::NotSignedIn));
}

#[test]
fn gives_up_early_when_there_is_no_connection() {
    let mut stream = Stream::default();
    let lines_read = include_str!("streams/offline.jsonl")
        .lines()
        .take_while(|l| {
            stream.feed(l);
            stream.give_up().is_none()
        })
        .count();
    assert_eq!(stream.give_up(), Some(Problem::NoConnection));
    assert!(lines_read <= 4, "read {lines_read} lines first");
}

#[test]
fn rubbish_in_the_stream_is_ignored() {
    let (stream, news) =
        replay("\n???\n{}\n[1]\n{\"type\":5}\n{\"type\":\"assistant\"}\n{\"type\":\"user\"}\n");
    assert!(news.is_empty());
    assert!(matches!(stream.finish("went wrong"), Err(Problem::Other(s)) if s == "went wrong"));
}

#[test]
fn status_tells_the_three_cases_apart() {
    assert_eq!(fake("").status(), Status::Ready);
    assert_eq!(fake("signed-out").status(), Status::NotSignedIn);
    let missing = Claude::with_program("no-such-folder/claude.exe", &[]);
    assert_eq!(missing.status(), Status::NotInstalled);
    let asked = missing.ask(&Request::new("hi"), &Cancel::default(), &mut |_| {});
    assert_eq!(asked, Err(Problem::NotInstalled));
}

#[test]
fn failures_give_a_clear_reason() {
    let ask = |mode: &str| fake(mode).ask(&Request::new("hi"), &Cancel::default(), &mut |_| {});
    assert_eq!(ask("signed-out"), Err(Problem::NotSignedIn));
    assert_eq!(ask("limit"), Err(Problem::UsageLimit(Some(4102444800))));
    assert_eq!(ask("credits"), Err(Problem::NeedsCredits));
    assert_eq!(ask("old"), Err(Problem::TooOld));
    assert!(matches!(ask("crash"), Err(Problem::Other(_))));
    let start = Instant::now();
    assert_eq!(ask("offline"), Err(Problem::NoConnection));
    assert!(start.elapsed() < Duration::from_secs(10));
}

#[test]
fn the_learner_can_stop_a_request() {
    let cancel = Cancel::default();
    let other = cancel.clone();
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(300));
        other.cancel();
    });
    let start = Instant::now();
    let asked = fake("slow").ask(&Request::new("hi"), &cancel, &mut |_| {});
    assert_eq!(asked, Err(Problem::Stopped));
    assert!(start.elapsed() < Duration::from_secs(5));
}

#[test]
fn uses_the_learners_own_sign_in_and_only_the_tools_it_needs() {
    let claude = Claude::with_program(common::fake_program(), &[("FAKE_CLAUDE", "")]);
    let ask = |r: Request| -> Value {
        let reply = claude.ask(&r, &Cancel::default(), &mut |_| {}).unwrap();
        serde_json::from_str(&reply.text).unwrap()
    };
    let args = |v: &Value| -> Vec<String> { serde_json::from_value(v["args"].clone()).unwrap() };
    let after = |a: &[String], name: &str| a[a.iter().position(|x| x == name).unwrap() + 1].clone();

    let told = ask(Request::new("x".repeat(2_000_000)));
    assert_eq!(told["prompt_chars"], 2_000_000, "a whole book gets through");
    assert_eq!(told["has_api_key"], false);
    assert_eq!(told["in_session"], false);
    assert_eq!(after(&args(&told), "--tools"), "");

    let schema = json!({"type":"object","properties":{"a \"b\" 100%":{"type":"string"}}});
    let told = ask(Request::new("hi")
        .web()
        .schema(schema.clone())
        .block_sites(&["a.example", "b.example"]));
    let args = args(&told);
    assert_eq!(after(&args, "--tools"), "WebSearch,WebFetch");
    assert_eq!(
        after(&args, "--disallowedTools"),
        "WebFetch(domain:a.example),WebFetch(domain:www.a.example),\
         WebFetch(domain:b.example),WebFetch(domain:www.b.example)"
    );
    assert_eq!(
        serde_json::from_str::<Value>(&after(&args, "--json-schema")).unwrap(),
        schema
    );
    assert!(args.iter().all(|a| !a.contains('\n')));
}
