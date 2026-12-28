#![allow(dead_code)]

use std::path::PathBuf;

use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use datajack::claude::Claude;
use datajack::settings::Store;
use datajack::ui::{App, Colors, draw};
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
        Desk {
            app: App::new(claude, Colors::Full, fresh_store()),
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
        while self.app.job.is_some() {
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
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    let n = NEXT.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!("datajack-tests-{}", std::process::id()));
    Store::new(dir.join(n.to_string()).join("settings.json"))
}
