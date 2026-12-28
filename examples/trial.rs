//! Tries DataJack's writing out on the real Claude, and saves what came back to read.
//!
//!     cargo run --example trial -- topics
//!
//! This uses the Claude plan you are signed in to.

use std::fmt::Write;

use datajack::claude::{Cancel, Claude, Problem, Request};
use datajack::teach::{Explainer, Explanation, Level, Research, count_words};

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("link") => link(),
        Some("topics") => topics(),
        Some("levels") => levels(),
        Some("research") => research(),
        Some("library") => library(),
        Some("file") => file(&args[1..]),
        Some("browser") => {
            datajack::browser::open("https://www.nps.gov/articles/howglaciersmove.htm").unwrap()
        }
        _ => eprintln!("Trials: link, topics, levels, research, library, file <path>, browser"),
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

/// Runs jobs a few at a time and gives back their results in order.
fn side_by_side<I: Sync, O: Send>(items: &[I], job: impl Fn(&I) -> O + Sync) -> Vec<O> {
    const AT_ONCE: usize = 5;
    items
        .chunks(AT_ONCE)
        .flat_map(|chunk| {
            std::thread::scope(|s| {
                let running: Vec<_> = chunk.iter().map(|i| s.spawn(|| job(i))).collect();
                running
                    .into_iter()
                    .map(|r| r.join().unwrap())
                    .collect::<Vec<_>>()
            })
        })
        .collect()
}

fn save(name: &str, text: &str) {
    let path = format!("docs/trials/{name}.md");
    std::fs::write(&path, text).unwrap();
    println!("Saved {path}");
}

/// Ten topics from different subjects, for Story 3.
const TOPICS: [&str; 10] = [
    "photosynthesis",
    "Mercury",
    "How does a mortgage work?",
    "the French Revolution",
    "recursion",
    "jazz",
    "Why is the sky blue?",
    "Bayes theorem",
    "stoicism",
    "how vaccines work",
];

fn topics() {
    let explainer = Explainer::new(Claude::new());
    let results = side_by_side(&TOPICS, |topic| {
        explainer.explain(topic, Level::One, None, &Cancel::default(), &mut |_| {})
    });
    let mut out = String::from("# Trial: ten topics at level 1\n");
    for (topic, result) in TOPICS.iter().zip(&results) {
        write_up(&mut out, topic, result);
    }
    save("ten-topics", &out);
}

fn write_up(out: &mut String, topic: &str, result: &Result<Explanation, Problem>) {
    writeln!(out, "\n## Typed: {topic}\n").unwrap();
    match result {
        Err(p) => writeln!(out, "FAILED: {p:?}").unwrap(),
        Ok(e) => {
            writeln!(out, "**{}** ({} words)\n", e.title, count_words(&e.text)).unwrap();
            if let Some(m) = &e.meaning {
                writeln!(out, "_{m}_\n").unwrap();
            }
            writeln!(out, "{}\n", e.text).unwrap();
            match &e.research {
                Research::Pages(pages) => {
                    writeln!(out, "Pages used:").unwrap();
                    pages
                        .iter()
                        .for_each(|p| writeln!(out, "- {}: {}", p.name, p.url).unwrap());
                }
                other => writeln!(out, "Not researched: {other:?}").unwrap(),
            }
        }
    }
}

/// Three topics at all five levels, for Story 6. Each is deepened from the one before,
/// the way "Go deeper" does it.
fn levels() {
    let explainer = Explainer::new(Claude::new());
    let topics = ["photosynthesis", "inflation", "the causes of World War I"];
    let results = side_by_side(&topics, |topic| {
        let mut done: Vec<Result<Explanation, Problem>> = Vec::new();
        for level in Level::ALL {
            let before = done.last().and_then(|r| r.as_ref().ok());
            let next = explainer.explain(topic, level, before, &Cancel::default(), &mut |_| {});
            done.push(next);
        }
        done
    });
    let mut out = String::from("# Trial: three topics at five levels\n");
    for (topic, results) in topics.iter().zip(&results) {
        for (level, result) in Level::ALL.iter().zip(results) {
            let label = format!("{topic}, level {}: {}", level.number(), level.name());
            write_up(&mut out, &label, result);
        }
    }
    save("five-levels", &out);
}

/// Topics that need fresh facts, that sources disagree on, and that nobody has written about.
fn research() {
    let explainer = Explainer::new(Claude::new());
    let topics = [
        "Which is longer, the Nile or the Amazon?",
        "When did people first reach the Americas?",
        "the most recent total solar eclipse",
        "the blorvik zentation method of Quandle Fosterwick",
    ];
    let start = std::time::Instant::now();
    let results = side_by_side(&topics, |topic| {
        let mut steps = String::new();
        let result = explainer.explain(topic, Level::One, None, &Cancel::default(), &mut |p| {
            writeln!(steps, "- {:.1}s {p:?}", start.elapsed().as_secs_f32()).unwrap();
        });
        (result, steps, start.elapsed())
    });
    let mut out = String::from("# Trial: research on the web\n");
    for (topic, (result, steps, took)) in topics.iter().zip(&results) {
        write_up(&mut out, topic, result);
        writeln!(
            out,
            "\nWhat Claude did ({:.0} seconds):\n{steps}",
            took.as_secs_f32()
        )
        .unwrap();
    }
    save("research", &out);
}

fn library() {
    use datajack::books::Library;
    let library = Library::default();
    let timed = |label: &str, job: &dyn Fn() -> String| {
        let start = std::time::Instant::now();
        let said = job();
        println!("{label} ({:.1}s): {said}", start.elapsed().as_secs_f32());
    };
    for (title, author) in [
        ("Pride and Prejudice", ""),
        ("War and Peace", "Tolstoy"),
        ("Les Misérables", "victor hugo"),
        ("Dune", "Frank Herbert"),
        ("Atomic Habits", ""),
    ] {
        timed(
            &format!("{title} / {author}"),
            &|| match library.search(title, author) {
                Ok(found) => found
                    .iter()
                    .map(|m| {
                        format!(
                            "\n    {} | {} | {} | {}",
                            m.id, m.title, m.author, m.language
                        )
                    })
                    .collect(),
                Err(p) => format!("{p:?}"),
            },
        );
    }
    for id in [2600, 1342] {
        timed(&format!("text of {id}"), &|| match library.text(id) {
            Ok(t) => {
                let end: String = t
                    .chars()
                    .rev()
                    .take(90)
                    .collect::<Vec<_>>()
                    .into_iter()
                    .rev()
                    .collect();
                format!(
                    "{} letters, from {:?} to {end:?}",
                    t.chars().count(),
                    t.chars().take(60).collect::<String>()
                )
            }
            Err(p) => format!("{p:?}"),
        });
    }
}

fn file(paths: &[String]) {
    use datajack::books::FileReader;
    let folder = std::env::current_exe().unwrap();
    let program = folder
        .ancestors()
        .map(|d| d.join(format!("datajack{}", std::env::consts::EXE_SUFFIX)))
        .find(|p| p.is_file())
        .expect("build datajack first");
    let reader = FileReader::with_program(program);
    for path in paths {
        let start = std::time::Instant::now();
        let took = |s: std::time::Instant| s.elapsed().as_secs_f32();
        match reader.read(path.as_ref(), &Cancel::default()) {
            Ok(b) => {
                let count = b.text.chars().count();
                let middle: String = b.text.chars().skip(count / 2).take(300).collect();
                println!(
                    "{path} ({:.1}s)\n  {} / {:?}, {count} letters\n  {middle:?}",
                    took(start),
                    b.title,
                    b.author
                );
            }
            Err(p) => println!("{path} ({:.1}s)\n  {p:?}: {}", took(start), p.message()),
        }
    }
}
