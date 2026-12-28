//! Tries DataJack's writing out on the real Claude, and saves what came back to read.
//!
//!     cargo run --example trial -- link
//!
//! This uses the Claude plan you are signed in to.

use datajack::claude::{Cancel, Claude, Request};

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("link") => link(),
        _ => eprintln!("Trials: link"),
    }
}

fn link() {
    let claude = Claude::new();
    println!("status: {:?}", claude.status());
    let start = std::time::Instant::now();
    let reply = claude.ask(
        &Request::new("Say hello to a new learner in one short sentence."),
        &Cancel::default(),
        &mut |p| println!("progress: {p:?}"),
    );
    match reply {
        Ok(r) => println!("reply: {}", r.text),
        Err(p) => println!("problem: {p:?} {:?}", p.message()),
    }
    println!("took {:.1}s", start.elapsed().as_secs_f32());
}
