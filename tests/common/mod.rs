#![allow(dead_code)]

use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use std::path::PathBuf;

use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use datajack::books::{FileReader, Library};
use datajack::claude::Claude;
use datajack::settings::Store;
use datajack::teach::Level;
use datajack::ui::{App, Colors, Motion, draw};
use flate2::Compression;
use flate2::write::GzEncoder;
use ratatui::Terminal;
use ratatui::backend::TestBackend;
use ratatui::crossterm::event::{Event, KeyCode, KeyEvent, KeyModifiers};

/// The stand-in for Claude, which cargo builds along with the tests.
pub fn fake_program() -> PathBuf {
    let name = format!("fake-claude{}", std::env::consts::EXE_SUFFIX);
    std::env::current_exe()
        .unwrap()
        .ancestors()
        .map(|dir| dir.join("examples").join(&name))
        .find(|p| p.is_file())
        .expect("run the tests with plain `cargo test`, which builds the stand-in")
}

pub fn fake(mode: &str) -> Claude {
    Claude::with_program(fake_program(), &[("FAKE_CLAUDE", mode)])
}

/// A small library on this computer, with a catalog and the texts of a few books.
pub fn library() -> Library {
    const CATALOG: &str = "Text#,Type,Issued,Title,Language,Authors,Subjects,LoCC,Bookshelves
1,Text,x,Only One,en,\"Lone, Ann, 1800-1850\",x,PR,x
2,Text,x,Twice Told,en,\"Hawthorne, Nathaniel, 1804-1864\",x,PR,x
3,Text,x,Twice Told Again,fr,\"Other, Bo, 1804-1864\",x,PR,x
5,Text,x,Only One,en,\"Lone, Ann, 1800-1850\",x,PR,x
4,Text,x,Silent Book,en,\"Quiet, Cy, 1804-1864\",x,PR,x
";
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = format!("http://{}", listener.local_addr().unwrap());
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let mut stream = stream.unwrap();
            let mut lines = BufReader::new(stream.try_clone().unwrap()).lines();
            let first = lines.next().unwrap().unwrap();
            while lines.next().is_some_and(|l| !l.unwrap().is_empty()) {}
            let (status, body) = match first.split(' ').nth(1).unwrap() {
                "/catalog" => {
                    let mut z = GzEncoder::new(Vec::new(), Compression::fast());
                    z.write_all(CATALOG.as_bytes()).unwrap();
                    ("200 OK", z.finish().unwrap())
                }
                "/cache/epub/1/pg1.txt" => ("200 OK", b"The only story.".to_vec()),
                "/cache/epub/3/pg3.txt" => ("200 OK", b"The second story.".to_vec()),
                _ => ("404 Not Found", Vec::new()),
            };
            let size = body.len();
            let head =
                format!("HTTP/1.1 {status}\r\nContent-Length: {size}\r\nConnection: close\r\n\r\n");
            let _ = stream.write_all(head.as_bytes());
            let _ = stream.write_all(&body);
        }
    });
    Library::new(fresh_folder(), &format!("{address}/catalog"), &address)
}

/// The app on a pretend screen, with a stand-in for Claude.
pub struct Desk {
    pub app: App,
    terminal: Terminal<TestBackend>,
}

impl Desk {
    pub fn new(env: &[(&str, &str)]) -> Self {
        Self::sized(env, 100, 40)
    }

    pub fn sized(env: &[(&str, &str)], width: u16, height: u16) -> Self {
        let mut all = vec![("FAKE_CLAUDE", "write")];
        all.extend(env);
        let claude = Claude::with_program(fake_program(), &all);
        let mut app = App::new(claude, Colors::Full, fresh_store());
        app.books.shelves =
            Library::new(fresh_folder(), "http://127.0.0.1:9", "http://127.0.0.1:9");
        app.books.files = Some(FileReader::with_program(env!("CARGO_BIN_EXE_datajack")));
        // Tests must never touch the real clipboard.
        app.clipboard = |_| Ok(());
        // Tests of movement turn it back on.
        app.settings.motion = Motion::Off;
        app.settings.level = Level::Elementary;
        Desk {
            app,
            terminal: Terminal::new(TestBackend::new(width, height)).unwrap(),
        }
    }

    pub fn press(&mut self, code: KeyCode) -> &mut Self {
        self.app
            .event(Event::Key(KeyEvent::new(code, KeyModifiers::NONE)));
        self
    }

    pub fn typed(&mut self, text: &str) -> &mut Self {
        text.chars().for_each(|c| {
            self.press(KeyCode::Char(c));
        });
        self
    }

    /// Waits for background work to end.
    pub fn wait(&mut self) -> &mut Self {
        let start = Instant::now();
        while self.app.busy() {
            assert!(start.elapsed() < Duration::from_secs(20), "still working");
            self.app.catch_up();
            std::thread::sleep(Duration::from_millis(5));
        }
        self
    }

    /// Draws the screen and gives its text back.
    pub fn screen(&mut self) -> String {
        let app = &mut self.app;
        self.terminal.draw(|f| draw(f, app)).unwrap();
        let buffer = self.terminal.backend().buffer();
        let width = buffer.area.width as usize;
        buffer
            .content
            .chunks(width)
            .map(|row| {
                row.iter()
                    .map(|c| c.symbol())
                    .collect::<String>()
                    .trim_end()
                    .to_string()
            })
            .collect::<Vec<_>>()
            .join("\n")
    }

    #[track_caller]
    pub fn sees(&mut self, text: &str) -> &mut Self {
        let screen = self.screen();
        assert!(screen.contains(text), "no {text:?} on:\n{screen}");
        self
    }

    #[track_caller]
    pub fn sees_no(&mut self, text: &str) -> &mut Self {
        let screen = self.screen();
        assert!(!screen.contains(text), "{text:?} is on:\n{screen}");
        self
    }
}

/// A settings file that does not exist yet, in a folder of its own.
pub fn fresh_store() -> Store {
    Store::new(fresh_folder().join("settings.json"))
}

/// A folder no other test uses. It may not exist yet.
pub fn fresh_folder() -> PathBuf {
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    let n = NEXT.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!("datajack-tests-{}", std::process::id()));
    dir.join(n.to_string())
}
