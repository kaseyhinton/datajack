//! Stands in for the `claude` program in tests.
//!
//! `FAKE_CLAUDE` picks how it behaves. Without it, it answers like a healthy Claude.

use std::io::{Read, Write};
use std::time::Duration;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mode = std::env::var("FAKE_CLAUDE").unwrap_or_default();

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
            println!(
                "{}",
                r#"{"type":"rate_limit_event","rate_limit_info":{"status":"rejected","resetsAt":4102444800,"isUsingOverage":false}}"#
            );
            println!(
                "{}",
                r#"{"type":"result","subtype":"success","is_error":true,"api_error_status":429,"result":"You've hit your limit"}"#
            );
            std::process::exit(1);
        }
        "old" => {
            eprintln!("error: unknown option '--safe-mode'");
            std::process::exit(1);
        }
        "crash" => std::process::exit(3),
        "slow" => std::thread::sleep(Duration::from_secs(60)),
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
