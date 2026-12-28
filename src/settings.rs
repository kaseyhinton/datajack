//! What DataJack remembers between visits. It stays on this computer.

use std::io;
use std::path::PathBuf;

use serde_json::{Value, json};

use crate::teach::Level;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Settings {
    /// The level the learner chose to be taught at.
    pub level: Level,
}

/// The file the settings live in.
#[derive(Debug, Clone)]
pub struct Store {
    path: PathBuf,
}

impl Store {
    pub fn new(path: impl Into<PathBuf>) -> Self {
        Store { path: path.into() }
    }

    /// The learner's own settings file.
    pub fn standard() -> Self {
        Store::new(crate::paths::home().join("settings.json"))
    }

    /// Reads the settings. Anything missing or unreadable falls back to its default,
    /// one setting at a time.
    pub fn load(&self) -> Settings {
        let saved: Value = std::fs::read(&self.path)
            .ok()
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .unwrap_or_default();
        let level = saved["level"]
            .as_u64()
            .and_then(|n| u8::try_from(n).ok())
            .and_then(Level::from_number)
            .unwrap_or_default();
        Settings { level }
    }

    /// Saves the settings. A crash part way leaves the old file whole.
    pub fn save(&self, settings: &Settings) -> io::Result<()> {
        if let Some(dir) = self.path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let text = format!("{:#}\n", json!({ "level": settings.level.number() }));
        let part = self.path.with_extension("part");
        std::fs::write(&part, text)?;
        std::fs::rename(part, &self.path)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn store(name: &str) -> Store {
        let dir = std::env::temp_dir().join(format!("datajack-{name}-{}", std::process::id()));
        Store::new(dir.join("settings.json"))
    }

    fn clean(store: Store) {
        std::fs::remove_dir_all(store.path.parent().unwrap()).unwrap();
    }

    #[test]
    fn remembers_the_level() {
        let s = store("remember");
        for level in Level::ALL {
            s.save(&Settings { level }).unwrap();
            assert_eq!(s.load().level, level);
        }
        clean(s);
    }

    #[test]
    fn starts_at_level_1_when_nothing_can_be_read() {
        let s = store("unreadable");
        assert_eq!(s.load().level, Level::One, "no file");
        s.save(&Settings::default()).unwrap();
        for text in [
            "",
            "{",
            "[]",
            "{}",
            r#"{"level":0}"#,
            r#"{"level":6}"#,
            r#"{"level":999}"#,
            r#"{"level":"3"}"#,
            r#"{"level":-1}"#,
            "\u{0}\u{1}",
        ] {
            std::fs::write(&s.path, text).unwrap();
            assert_eq!(s.load().level, Level::One, "{text:?}");
        }
        clean(s);
    }
}
