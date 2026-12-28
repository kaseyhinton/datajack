//! Stands in for the `claude` program in tests.
//!
//! `FAKE_CLAUDE` picks how it behaves. Without it, it answers like a healthy Claude.

use std::io::{Read, Write};
use std::time::Duration;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut mode = std::env::var("FAKE_CLAUDE").unwrap_or_default();
    // "@file" reads the behaviour from a file, so a test can change it part way.
    if let Some(file) = mode.strip_prefix('@') {
        mode = std::fs::read_to_string(file).unwrap().trim().to_string();
    }

    if args.starts_with(&["auth".into(), "status".into()]) {
        let signed_in = mode != "signed-out";
        println!("{{\"loggedIn\": {signed_in}}}");
        std::process::exit(if signed_in { 0 } else { 1 });
    }

    let mut prompt = String::new();
    std::io::stdin().read_to_string(&mut prompt).unwrap();

    match mode.as_str() {
        "signed-out" => print!("{}", include_str!("../streams/signed-out.jsonl")),
        "offline" => {
            print!("{}", include_str!("../streams/offline.jsonl"));
            std::io::stdout().flush().unwrap();
            // The real one keeps retrying for minutes.
            std::thread::sleep(Duration::from_secs(60));
        }
        "limit" => {
            print_line(
                r#"{"type":"rate_limit_event","rate_limit_info":{"status":"rejected","resetsAt":4102444800,"isUsingOverage":false}}"#,
            );
            print_line(
                r#"{"type":"result","subtype":"success","is_error":true,"api_error_status":429,"result":"You've hit your limit"}"#,
            );
            std::process::exit(1);
        }
        "old" => {
            eprintln!("error: unknown option '--safe-mode'");
            std::process::exit(1);
        }
        "crash" => std::process::exit(3),
        "slow" => std::thread::sleep(Duration::from_secs(60)),
        "write" => write_answer(&args, &prompt),
        // Reports what it was given, so tests can check it.
        _ => {
            let told = serde_json::json!({
                "args": args,
                "prompt_chars": prompt.chars().count(),
                "has_api_key": std::env::var_os("ANTHROPIC_API_KEY").is_some(),
                "in_session": std::env::var_os("CLAUDECODE").is_some(),
            });
            println!("{}", serde_json::json!({"type":"system","subtype":"init"}));
            println!(
                "{}",
                serde_json::json!({
                "type":"result","subtype":"success","is_error":false,"result":told.to_string()})
            );
        }
    }
}

fn print_line(line: &str) {
    println!("{line}");
}

fn say(value: serde_json::Value) {
    println!("{value}");
    std::io::stdout().flush().unwrap();
}

/// Gives a made-up answer in the shape that was asked for.
fn write_answer(args: &[String], prompt: &str) {
    let at = args
        .iter()
        .position(|a| a == "--json-schema")
        .expect("a schema");
    let schema: serde_json::Value = serde_json::from_str(&args[at + 1]).unwrap();
    let shape = &schema["properties"];
    say(serde_json::json!({"type":"system","subtype":"init"}));

    if let Some(ms) = std::env::var("FAKE_DELAY")
        .ok()
        .and_then(|n| n.parse().ok())
    {
        std::thread::sleep(Duration::from_millis(ms));
    }
    let number = |name: &str| {
        std::env::var(name)
            .ok()
            .and_then(|n| n.parse::<usize>().ok())
    };
    let answer = if shape.get("text").is_some() {
        let words = if prompt.contains("Rewrite it") {
            number("FAKE_SHORTER").unwrap_or(120)
        } else {
            number("FAKE_WORDS").unwrap_or(120)
        };
        let sentence = "One small idea fits into **ten** plain words quite easily. ";
        let level = prompt
            .split_once("at level ")
            .map_or("?", |(_, rest)| &rest[..1]);
        let text = match words {
            0 => String::new(),
            _ => format!("LEVEL{level} {}", sentence.repeat(words / 10)),
        };
        serde_json::json!({"title":"Test topic","meaning":"","text":text})
    } else {
        panic!("the stand-in does not know this shape: {shape}");
    };
    say(serde_json::json!({
        "type":"result","subtype":"success","is_error":false,"result":"","structured_output":answer}));
}
