//! Runs DataJack in a hidden terminal, presses keys, and takes pictures of the screen.
//!
//!     cargo run --example look -- <folder for pictures> 100x30 "type:jazz" key:enter "wait:Stop" shot:waiting
//!
//! Steps: `type:text`, `key:name`, `wait:text` (up to 90 seconds), `gone:text`, `sleep:ms`,
//! `size:WxH`, `shot:name` (prints the screen, and saves it with its colours as a web page),
//! `snap:name` (the same, with no pause first), `lag:count` (times letters from key to screen).
//! `film:name` (from here on, saves every change of the screen as a web page named after its milliseconds).
//! `drag:X,Y,X,Y` (marks text with the mouse, counted from 1), `click:X,Y`, `wheel:up` and `wheel:down`.
//! Dragging copies to the real clipboard. With `early` as the first step, it does not wait for the opening to end.

use std::io::{Read, Write};
use std::num::NonZeroU16;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use portable_pty::{CommandBuilder, PtySize, native_pty_system};

type Shared = Arc<Mutex<vt100::Parser>>;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [folder, size, steps @ ..] = args.as_slice() else {
        eprintln!("Usage: look <folder> <width>x<height> <steps>");
        std::process::exit(2);
    };
    let (w, h) = parse_size(size);
    std::fs::create_dir_all(folder).unwrap();

    let program = std::env::current_exe()
        .unwrap()
        .ancestors()
        .map(|d| d.join(format!("datajack{}", std::env::consts::EXE_SUFFIX)))
        .find(|p| p.is_file())
        .expect("build datajack first");
    let pty = native_pty_system().openpty(pty_size(w, h)).unwrap();
    let mut command = CommandBuilder::new(program);
    command.cwd(std::env::current_dir().unwrap());
    let mut child = pty.slave.spawn_command(command).unwrap();
    drop(pty.slave);

    let screen: Shared = Arc::new(Mutex::new(vt100::Parser::new(cells(h), cells(w), 0)));
    let writer = Arc::new(Mutex::new(pty.master.take_writer().unwrap()));
    let mut reader = pty.master.try_clone_reader().unwrap();
    let (their_screen, their_writer) = (screen.clone(), writer.clone());
    std::thread::spawn(move || {
        let mut buffer = [0; 65536];
        while let Ok(n @ 1..) = reader.read(&mut buffer) {
            // Windows asks where the cursor is, and waits for an answer.
            if buffer[..n].windows(4).any(|w| w == b"\x1b[6n") {
                let _ = their_writer.lock().unwrap().write_all(b"\x1b[1;1R");
            }
            their_screen.lock().unwrap().process(&buffer[..n]);
        }
    });

    let send = |bytes: &[u8]| {
        let mut w = writer.lock().unwrap();
        w.write_all(bytes).unwrap();
        w.flush().unwrap();
    };
    let has = |text: &str| screen.lock().unwrap().screen().contents().contains(text);
    let wait = |text: &str, there: bool| {
        let start = Instant::now();
        while has(text) != there {
            if start.elapsed() > Duration::from_secs(90) {
                println!("{}", rows(screen.lock().unwrap().screen()));
                eprintln!("Gave up waiting: {text:?} there={there}");
                std::process::exit(1);
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        println!(
            "({text:?} there={there} after {:.1}s)",
            start.elapsed().as_secs_f32()
        );
    };

    let early = steps.first().is_some_and(|s| s == "early");
    if !early {
        // Past the opening.
        wait("Learn", true);
    }
    for step in &steps[usize::from(early)..] {
        let (what, value) = step.split_once(':').unwrap_or((step, ""));
        match what {
            "type" => send(value.as_bytes()),
            "key" => send(key(value)),
            "drag" => {
                let at: Vec<u16> = value.split(',').map(|n| n.parse().unwrap()).collect();
                let [x, y, to_x, to_y] = at[..] else {
                    panic!("drag needs four numbers")
                };
                // Down, along, and up again, as a terminal reports the left button.
                for (button, x, y, end) in
                    [(0, x, y, 'M'), (32, to_x, to_y, 'M'), (0, to_x, to_y, 'm')]
                {
                    send(format!("\x1b[<{button};{x};{y}{end}").as_bytes());
                    std::thread::sleep(Duration::from_millis(30));
                }
            }
            "click" => {
                let (x, y) = value.split_once(',').expect("click needs two numbers");
                send(format!("\x1b[<0;{x};{y}M\x1b[<0;{x};{y}m").as_bytes());
            }
            "wheel" => send(match value {
                "up" => b"\x1b[<64;20;10M",
                _ => b"\x1b[<65;20;10M",
            }),
            "film" => film(screen.clone(), format!("{folder}/{value}")),
            "wait" => wait(value, true),
            "gone" => wait(value, false),
            "sleep" => std::thread::sleep(Duration::from_millis(value.parse().unwrap())),
            "size" => {
                let (w, h) = parse_size(value);
                screen
                    .lock()
                    .unwrap()
                    .screen_mut()
                    .set_size(cells(h), cells(w));
                pty.master.resize(pty_size(w, h)).unwrap();
            }
            "lag" => {
                // Types letters one by one and times how long each takes to show up.
                let count = |c: char| {
                    let text = screen.lock().unwrap().screen().contents();
                    text.chars().filter(|x| *x == c).count()
                };
                let mut times = Vec::new();
                for i in 0..value.parse::<usize>().unwrap() {
                    // Letters that are rare on every screen.
                    let letter = ['z', 'j'][i % 2];
                    let (before, start) = (count(letter), Instant::now());
                    send(letter.to_string().as_bytes());
                    while count(letter) == before && start.elapsed() < Duration::from_secs(2) {
                        std::thread::sleep(Duration::from_micros(500));
                    }
                    times.push(start.elapsed().as_secs_f32() * 1000.0);
                    std::thread::sleep(Duration::from_millis(37));
                }
                times.sort_by(f32::total_cmp);
                println!(
                    "(key to screen: middle {:.0} ms, slowest {:.0} ms, of {})",
                    times[times.len() / 2],
                    times[times.len() - 1],
                    times.len()
                );
            }
            "shot" | "snap" => {
                if what == "shot" {
                    std::thread::sleep(Duration::from_millis(120));
                }
                let screen = screen.lock().unwrap();
                println!("===== {value}\n{}", rows(screen.screen()));
                std::fs::write(format!("{folder}/{value}.html"), page(screen.screen())).unwrap();
            }
            _ => panic!("unknown step {step}"),
        }
        std::thread::sleep(Duration::from_millis(30));
    }
    match child.try_wait() {
        Ok(Some(status)) => println!("(the app has closed: {status:?})"),
        _ => {
            let _ = child.kill();
        }
    }
    std::process::exit(0);
}

/// Saves the screen in the background, every time it has changed.
fn film(screen: Shared, folder: String) {
    std::fs::create_dir_all(&folder).unwrap();
    let start = Instant::now();
    std::thread::spawn(move || {
        let mut last = String::new();
        loop {
            let now = page(screen.lock().unwrap().screen());
            if now != last {
                let at = start.elapsed().as_millis();
                std::fs::write(format!("{folder}/{at:08}.html"), &now).unwrap();
                last = now;
            }
            std::thread::sleep(Duration::from_millis(60));
        }
    });
}

/// The text on the screen, line by line.
fn rows(screen: &vt100::Screen) -> String {
    let (_, width) = screen.size();
    let rows: Vec<String> = screen
        .rows(0, width.get())
        .map(|r| r.trim_end().to_string())
        .collect();
    rows.join("\n").trim_end().to_string()
}

fn parse_size(text: &str) -> (u16, u16) {
    let (w, h) = text.split_once('x').expect("a size such as 100x30");
    (w.parse().unwrap(), h.parse().unwrap())
}

fn cells(n: u16) -> NonZeroU16 {
    NonZeroU16::new(n).expect("a size above zero")
}

fn pty_size(cols: u16, rows: u16) -> PtySize {
    PtySize {
        rows,
        cols,
        pixel_width: 0,
        pixel_height: 0,
    }
}

fn key(name: &str) -> &'static [u8] {
    match name {
        "enter" => b"\r",
        "esc" => b"\x1b",
        "tab" => b"\t",
        "backtab" => b"\x1b[Z",
        "up" => b"\x1b[A",
        "down" => b"\x1b[B",
        "right" => b"\x1b[C",
        "left" => b"\x1b[D",
        "pgup" => b"\x1b[5~",
        "pgdn" => b"\x1b[6~",
        "backspace" => b"\x7f",
        "f1" => b"\x1bOP",
        "f2" => b"\x1bOQ",
        "f3" => b"\x1bOR",
        "f4" => b"\x1bOS",
        "f5" => b"\x1b[15~",
        "delete" => b"\x1b[3~",
        "ctrl-q" => b"\x11",
        "ctrl-u" => b"\x15",
        _ => panic!("unknown key {name}"),
    }
}

/// The screen as a web page with the same colours.
fn page(screen: &vt100::Screen) -> String {
    let (rows, cols) = screen.size();
    let mut out = String::from(
        "<!DOCTYPE html><meta charset=utf-8><style>body{margin:0;background:#0c0c0c;color:#ccc}\
         pre{margin:8px;font:16px/19px 'Cascadia Mono',Consolas,monospace}</style><pre>",
    );
    for r in 0..rows.get() {
        for c in 0..cols.get() {
            let cell = screen.cell(r, c).unwrap();
            if cell.is_wide_continuation() {
                continue;
            }
            let (mut fg, mut bg) = (css(cell.fgcolor(), "#ccc"), css(cell.bgcolor(), "#0c0c0c"));
            if cell.inverse() {
                std::mem::swap(&mut fg, &mut bg);
            }
            let weight = match (cell.bold(), cell.dim()) {
                (true, _) => ";font-weight:bold",
                (_, true) => ";opacity:.55",
                _ => "",
            };
            let text = match cell.contents() {
                "" => " ",
                "<" => "&lt;",
                "&" => "&amp;",
                other => other,
            };
            out += &format!("<span style='color:{fg};background:{bg}{weight}'>{text}</span>");
        }
        out.push('\n');
    }
    out + "</pre>"
}

fn css(color: vt100::Color, default: &str) -> String {
    const BASIC: [&str; 16] = [
        "#0c0c0c", "#c50f1f", "#13a10e", "#c19c00", "#0037da", "#881798", "#3a96dd", "#cccccc",
        "#767676", "#e74856", "#16c60c", "#f9f1a5", "#3b78ff", "#b4009e", "#61d6d6", "#f2f2f2",
    ];
    match color {
        vt100::Color::Default => default.into(),
        vt100::Color::Rgb(r, g, b) => format!("rgb({r},{g},{b})"),
        vt100::Color::Idx(i @ 0..16) => BASIC[i as usize].into(),
        vt100::Color::Idx(i @ 16..232) => {
            let step = |v: u8| if v == 0 { 0 } else { 55 + 40 * v as u32 };
            let i = i - 16;
            format!("rgb({},{},{})", step(i / 36), step(i / 6 % 6), step(i % 6))
        }
        vt100::Color::Idx(i) => {
            let v = 8 + 10 * (i as u32 - 232);
            format!("rgb({v},{v},{v})")
        }
    }
}
