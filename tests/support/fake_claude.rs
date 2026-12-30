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
        "credits" => {
            print_line(
                r#"{"type":"rate_limit_event","rate_limit_info":{"status":"rejected","resetsAt":4102444800,"isUsingOverage":false,"errorCode":"credits_required"}}"#,
            );
            print_line(
                r#"{"type":"result","subtype":"success","is_error":true,"api_error_status":429,"result":"Fable 5.2 requires usage credits. Switch to another model."}"#,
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
    let Some(at) = args.iter().position(|a| a == "--json-schema") else {
        // Notes on a part of a book: say how the part starts and ends.
        let (_, part) = prompt.split_once("<part>").unwrap();
        let (part, _) = part.rsplit_once("</part>").unwrap();
        if std::env::var("FAKE_BAD_PART").is_ok_and(|bad| part.contains(&bad)) {
            std::process::exit(3);
        }
        let words: Vec<&str> = part.split_whitespace().collect();
        let notes = format!("NOTE {} to {}.", words[0], words[words.len() - 1]);
        say(
            serde_json::json!({"type":"result","subtype":"success","is_error":false,"result":notes}),
        );
        return;
    };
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
    let answer = if shape.get("questions").is_some() {
        let count = number("FAKE_QUESTIONS").unwrap_or(3);
        let questions: Vec<serde_json::Value> = (1..=count)
            .map(|n| {
                serde_json::json!({"question": format!("Question number {n}?"),
                "answer": format!("Full answer {n}."), "step": n})
            })
            .collect();
        serde_json::json!({ "questions": questions })
    } else if shape.get("gaps").is_some() {
        let sentence = "One small idea fits into ten plain words quite easily.";
        let gap = |hidden: &str, kind: &str, decoys: &[&str]| {
            serde_json::json!({"sentence": sentence, "hidden": hidden, "kind": kind,
                "also_right": ["thought"], "decoys": decoys})
        };
        let gaps = vec![
            gap("idea", "term", &[]),
            gap("not there", "term", &[]),
            gap("plain", "term", &[]),
            gap("easily", "term", &[]),
            gap("into", "link", &["onto", "over", "under"]),
        ];
        serde_json::json!({ "gaps": gaps })
    } else if shape.get("lies").is_some() {
        // The false ones say so, so tests can tell them from the true ones.
        let lies: Vec<_> = (1..=7)
            .map(|i| {
                serde_json::json!({"statement": format!("Idea {i} is really sound."), "right": "sound",
                    "wrong": "fake", "also_right": ["solid"], "why": format!("Reason {i}.")})
            })
            .collect();
        serde_json::json!({ "lies": lies })
    } else if shape.get("got").is_some() {
        // Each answer says how it should be judged.
        let answers = prompt.split("<answer>\n").skip(1).last();
        let explanation = || prompt.split("<explanation>\n").last().unwrap();
        let answer = answers.unwrap_or_else(explanation);
        let got = ["full", "partly"]
            .into_iter()
            .find(|v| answer.starts_with(v))
            .unwrap_or("none");
        let next = prompt.matches("<pips_question>").count() + 1;
        serde_json::json!({"is_explanation": !answer.starts_with("pizza"), "reason": "That is not the topic.",
            "got": got, "why": format!("Judged {got}."), "question": format!("Pip asks {next}?"),
            "read_back": "I heard this much.", "look_up": "Read about the reason."})
    } else if shape.get("marks").is_some() {
        // The dump itself says how well it went.
        let (_, dump) = prompt.split_once("<learners_dump>\n").unwrap();
        let recall = ["full", "partly"]
            .into_iter()
            .find(|v| dump.starts_with(v))
            .unwrap_or("none");
        if shape["marks"].to_string().contains("main idea") {
            say(
                serde_json::json!({"type":"result","subtype":"success","is_error":false,"result":"",
                "structured_output":{"marks":[{"point":"An idea of the lesson.","recall":recall,"missing":""}],"mistakes":[]}}),
            );
            return;
        }
        serde_json::json!({"marks":[{"point":3,"recall":"full","missing":""},{"point":1,"recall":"full","missing":""},
            {"point":2,"recall":recall,"missing":"The second half."}],
            "mistakes": if dump.contains("wrong") { vec!["You mixed this up."] } else { vec![] }})
    } else if shape.get("claim_ok").is_some() {
        let ok = !prompt.contains("<claim>\nwhy");
        serde_json::json!({"claim_ok":ok,"reason":"That is a question.","attack":"Attack 1?"})
    } else if shape.get("ruling").is_some() {
        // Each defence says how it should be judged.
        let (_, defence) = prompt.rsplit_once("<defence>\n").unwrap();
        let ruling = ["held", "cracked"]
            .into_iter()
            .find(|v| defence.starts_with(v))
            .unwrap_or("broken");
        let next = prompt.matches("<attack>").count() + 1;
        serde_json::json!({"ruling":ruling,"why":format!("Judged {ruling}."),
            "attack":format!("Attack {next}?"),"held":"This part held.","broke":"",
            "open":"Go and find this out."})
    } else if shape.get("reply").is_some() {
        // Repeats the question and says what it was told, so tests can check it.
        let (_, rest) = prompt.split_once("<learners_question>\n").unwrap();
        let (question, _) = rest.split_once("\n</learners_question>").unwrap();
        let earlier = prompt.matches("<question>").count();
        let model = &args[args.iter().position(|a| a == "--model").unwrap() + 1];
        if question.contains("web") {
            research("");
        }
        serde_json::json!({"reply": format!("Reply to: {question}. Asked before: {earlier}. By {model}."),
            "pages_used":[{"name":"Page two","url":"https://two.example/b"}]})
    } else if shape.get("points").is_some() {
        // Says how many answers it was given, so tests can check that none was left out.
        let asked = prompt.matches("<question>").count();
        let longer = "One small idea fits into ten plain words quite easily. ".repeat(7);
        serde_json::json!({"points": ["The main point.", format!("Covers {asked} answers."), "", longer]})
    } else if shape.get("verdict").is_some() {
        // The answer itself says what the verdict should be.
        let (_, answer) = prompt.split_once("<learners_answer>\n").unwrap();
        let verdict = ["right", "partly"]
            .into_iter()
            .find(|v| answer.starts_with(v))
            .unwrap_or("missed");
        match std::env::var("FAKE_REASONS").as_deref() {
            Ok("none") => serde_json::json!({"verdict":verdict,"right":"","missed":""}),
            _ => serde_json::json!({"verdict":verdict,"right":"You knew this bit.",
                "missed":"You left this out, because it is easy to miss."}),
        }
    } else if shape.get("suits").is_some() {
        let suits = std::env::var_os("FAKE_NO_EXAMPLE").is_none();
        let moves = number("FAKE_MOVES").unwrap_or(3);
        let steps: Vec<serde_json::Value> = (1..=moves)
            .map(|n| {
                serde_json::json!({"done": format!("Did thing {n}."),
                "why": format!("Reason {n}.")})
            })
            .collect();
        serde_json::json!({"suits":suits,"problem":"The solved problem.","steps":steps,
            "similar_problem":"The problem to try.","similar_answer":"The answer is 42.",
            "similar_working":"Do the same things."})
    } else if shape.get("steps").is_some() {
        let words = if prompt.contains("Rewrite it") {
            number("FAKE_SHORTER").unwrap_or(120)
        } else {
            number("FAKE_WORDS").unwrap_or(120)
        };
        let sentence = "One small idea fits into **ten** plain words quite easily. ";
        let level = prompt
            .split_once("at level ")
            .map_or("?", |(_, rest)| &rest[..1]);
        // Three steps, together one word more than was asked for.
        let each = words / 30;
        let steps: Vec<serde_json::Value> = [
            ("Alpha", each),
            ("Beta", each),
            ("Gamma", (words / 10).saturating_sub(2 * each)),
        ]
        .into_iter()
        .map(|(name, count)| {
            let mark = match name {
                "Alpha" if words > 0 => format!("LEVEL{level} "),
                _ => String::new(),
            };
            serde_json::json!({"title": name, "text": format!("{mark}{}", sentence.repeat(count))})
        })
        .collect();
        let has_example = std::env::var("FAKE_TOPIC").as_deref() != Ok("history");
        research(&std::env::var("FAKE_WEB").unwrap_or_default());
        serde_json::json!({"title":"Test topic","meaning":"","steps":steps,"has_example":has_example,"pages_used":[
            {"name":"Page one","url":"https://one.example/a"},
            {"name":"Page two","url":"https://two.example/b"},
            {"name":"Made up","url":"https://made-up.example/c"}]})
    } else if shape.get("known").is_some() {
        match std::env::var_os("FAKE_UNKNOWN_BOOK") {
            Some(_) => serde_json::json!({"known":false,"overview":"","ideas":[]}),
            None => serde_json::json!({"known":true,"overview":"As I remember it.","ideas":[
                {"idea":"A remembered idea","detail":"The detail of it."}]}),
        }
    } else if shape.get("overview").is_some() {
        // Repeats what it was given, so tests can see that nothing was left out.
        let (_, given) = prompt.split_once("your own.").unwrap();
        let given: String = given
            .split_whitespace()
            .take(300)
            .collect::<Vec<_>>()
            .join(" ");
        serde_json::json!({"overview": format!("Summed up from: {given}."), "ideas":[
            {"idea":"First idea","detail":"The detail of it."},
            {"idea":"Second idea","detail":"More of it."}]})
    } else if shape.get("enough").is_some() {
        let mode = std::env::var("FAKE_WEB").unwrap_or_default();
        research(&mode);
        serde_json::json!({"title":"Known Book","author":"A. Writer","enough": mode != "thin",
            "notes":"What the web says.", "pages_used":[
            {"name":"Page one","url":"https://one.example/a"},
            {"name":"Made up","url":"https://made-up.example/c"}]})
    } else {
        panic!("the stand-in does not know this shape: {shape}");
    };
    say(serde_json::json!({
        "type":"result","subtype":"success","is_error":false,"result":"","structured_output":answer}));
}

/// Pretends to search the web and open two pages. "down" and "empty" make it go wrong.
fn research(mode: &str) {
    let tool = |id: &str, name: &str, input: serde_json::Value| {
        say(serde_json::json!({"type":"assistant","message":{"content":[
            {"type":"tool_use","id":id,"name":name,"input":input}]}}));
    };
    let result = |id: &str, ok: bool, details: serde_json::Value| {
        say(
            serde_json::json!({"type":"user","tool_use_result":details,"message":{"content":[
            {"type":"tool_result","tool_use_id":id,"content":"","is_error":!ok}]}}),
        );
    };
    let pause = std::env::var("FAKE_WEB_DELAY")
        .ok()
        .and_then(|n| n.parse().ok())
        .unwrap_or(0);
    tool("s", "WebSearch", serde_json::json!({"query":"test words"}));
    std::thread::sleep(Duration::from_millis(pause));
    result(
        "s",
        mode != "down",
        serde_json::json!({"results":[{"content":[
        {"title":"The first page","url":"https://one.example/a"}]}]}),
    );
    if mode == "empty" {
        return;
    }
    for (id, url) in [
        ("a", "https://one.example/a"),
        ("b", "https://two.example/b"),
    ] {
        tool(id, "WebFetch", serde_json::json!({"url":url}));
        result(id, mode != "down", serde_json::json!({"code":200}));
    }
}
