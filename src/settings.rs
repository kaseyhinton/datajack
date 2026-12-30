//! What DataJack remembers between visits. It stays on this computer.

use std::io;
use std::path::PathBuf;

use serde_json::{Value, json};

use crate::claude::Writer;
use crate::teach::Level;
use crate::ui::Motion;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Settings {
    /// The level the learner chose to be taught at.
    pub level: Level,
    /// How much the learner wants to see moving.
    pub motion: Motion,
    /// The Claude model that writes for the learner.
    pub writer: Writer,
    /// The most words an answer may have. None leaves it to the level.
    pub most_words: Option<usize>,
}

/// The limits on words that make sense. Less says nothing, and nothing here is longer.
pub const WORD_LIMITS: std::ops::RangeInclusive<usize> = 50..=1000;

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
        let level = saved["reader"].as_str().and_then(Level::from_name);
        let level = level.unwrap_or_else(|| older_level(&saved["level"]));
        let motion = saved["animation"]
            .as_str()
            .and_then(Motion::from_name)
            .unwrap_or_default();
        let writer = saved["model"]
            .as_str()
            .and_then(Writer::from_alias)
            .unwrap_or_default();
        let most_words = saved["most_words"]
            .as_u64()
            .and_then(|n| usize::try_from(n).ok())
            .filter(|n| WORD_LIMITS.contains(n));
        Settings {
            level,
            motion,
            writer,
            most_words,
        }
    }

    /// The folder for the learner's sessions, beside the settings.
    pub fn sessions(&self) -> PathBuf {
        self.path.with_file_name("sessions")
    }

    /// Saves the settings. A crash part way leaves the old file whole.
    pub fn save(&self, settings: &Settings) -> io::Result<()> {
        if let Some(dir) = self.path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let saved = json!({
            "reader": settings.level.name().to_lowercase(),
            "animation": settings.motion.name(),
            "model": settings.writer.alias(),
            "most_words": settings.most_words,
        });
        let text = format!("{saved:#}\n");
        let part = self.path.with_extension("part");
        std::fs::write(&part, text)?;
        std::fs::rename(part, &self.path)
    }
}

/// The level by its number, from before there was one for children. The first was for anyone new to
/// a topic, and the third and fourth were both for college.
fn older_level(saved: &Value) -> Level {
    match saved.as_u64() {
        Some(3 | 4) => Level::Advanced,
        Some(5) => Level::Elite,
        _ => Level::default(),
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
    fn remembers_every_choice() {
        let s = store("remember");
        for level in Level::ALL {
            for motion in Motion::ALL {
                for writer in Writer::ALL {
                    for most_words in [None, Some(50), Some(1000)] {
                        let settings = Settings {
                            level,
                            motion,
                            writer,
                            most_words,
                        };
                        s.save(&settings).unwrap();
                        assert_eq!(s.load(), settings);
                    }
                }
            }
        }
        clean(s);
    }

    #[test]
    fn starts_at_the_usual_level_when_nothing_can_be_read() {
        let s = store("unreadable");
        assert_eq!(s.load().level, Level::Moderate, "no file");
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
            r#"{"reader":"wizard"}"#,
            r#"{"reader":4}"#,
            "\u{0}\u{1}",
        ] {
            std::fs::write(&s.path, text).unwrap();
            assert_eq!(s.load().level, Level::Moderate, "{text:?}");
        }
        // Choices from before there was a level for children.
        for (old, new) in [(1, 2), (2, 2), (3, 3), (4, 3), (5, 5)] {
            std::fs::write(&s.path, format!("{{\"level\":{old}}}")).unwrap();
            assert_eq!(s.load().level.number(), new, "{old}");
        }
        // One bad setting does not lose the other.
        std::fs::write(
            &s.path,
            r#"{"reader":"professional","animation":"loud","model":"abacus","most_words":3}"#,
        )
        .unwrap();
        assert_eq!(
            s.load(),
            Settings {
                level: Level::Professional,
                motion: Motion::Full,
                writer: Writer::Sonnet,
                most_words: None,
            }
        );
        clean(s);
    }
}
