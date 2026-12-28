//! A box to type in.

use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

#[derive(Debug, Clone, Default)]
pub struct TextInput {
    chars: Vec<char>,
    cursor: usize,
    /// The next typed character replaces everything, like selected text.
    selected: bool,
}

/// More than anyone types, and enough to stop a pasted book from freezing the screen.
const MAX_CHARS: usize = 2000;

impl TextInput {
    pub fn text(&self) -> String {
        self.chars.iter().collect()
    }

    pub fn is_blank(&self) -> bool {
        self.chars.iter().all(|c| c.is_whitespace())
    }

    pub fn is_selected(&self) -> bool {
        self.selected && !self.chars.is_empty()
    }

    pub fn cursor(&self) -> usize {
        self.cursor
    }

    pub fn set(&mut self, text: &str) {
        self.chars = text.chars().take(MAX_CHARS).collect();
        self.cursor = self.chars.len();
        self.selected = false;
    }

    pub fn clear(&mut self) {
        self.set("");
    }

    pub fn select_all(&mut self) {
        self.cursor = self.chars.len();
        self.selected = true;
    }

    /// Adds typed or pasted text where the cursor is. Line breaks become spaces.
    pub fn insert(&mut self, text: &str) {
        if self.selected {
            self.clear();
        }
        for c in text.trim_end_matches(['\r', '\n']).chars() {
            if self.chars.len() >= MAX_CHARS {
                break;
            }
            let c = if c.is_whitespace() { ' ' } else { c };
            if !c.is_control() {
                self.chars.insert(self.cursor, c);
                self.cursor += 1;
            }
        }
    }

    /// Handles a key. Returns false for keys that mean nothing to a text box.
    pub fn key(&mut self, key: KeyEvent) -> bool {
        // AltGr arrives as Ctrl+Alt and types characters such as @ on many keyboards.
        let ctrl = key.modifiers.contains(KeyModifiers::CONTROL)
            && !key.modifiers.contains(KeyModifiers::ALT);
        match key.code {
            KeyCode::Char('u') if ctrl => self.clear(),
            KeyCode::Char('a') if ctrl => self.select_all(),
            KeyCode::Char('w') if ctrl => self.delete_word(),
            KeyCode::Char(_) if ctrl => return false,
            KeyCode::Char(c) => self.insert(c.encode_utf8(&mut [0; 4])),
            KeyCode::Backspace if self.is_selected() => self.clear(),
            KeyCode::Delete if self.is_selected() => self.clear(),
            KeyCode::Backspace if ctrl => self.delete_word(),
            KeyCode::Backspace => {
                if self.cursor > 0 {
                    self.cursor -= 1;
                    self.chars.remove(self.cursor);
                }
            }
            KeyCode::Delete => {
                if self.cursor < self.chars.len() {
                    self.chars.remove(self.cursor);
                }
            }
            KeyCode::Left if ctrl => self.cursor = self.word_start(),
            KeyCode::Left => self.cursor = self.cursor.saturating_sub(1),
            KeyCode::Right => self.cursor = (self.cursor + 1).min(self.chars.len()),
            KeyCode::Home => self.cursor = 0,
            KeyCode::End => self.cursor = self.chars.len(),
            _ => return false,
        }
        if matches!(
            key.code,
            KeyCode::Left | KeyCode::Right | KeyCode::Home | KeyCode::End
        ) {
            self.selected = false;
        }
        true
    }

    fn word_start(&self) -> usize {
        let mut at = self.cursor;
        while at > 0 && self.chars[at - 1] == ' ' {
            at -= 1;
        }
        while at > 0 && self.chars[at - 1] != ' ' {
            at -= 1;
        }
        at
    }

    fn delete_word(&mut self) {
        let start = self.word_start();
        self.chars.drain(start..self.cursor);
        self.cursor = start;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn press(input: &mut TextInput, codes: &[KeyCode]) {
        for c in codes {
            input.key(KeyEvent::new(*c, KeyModifiers::NONE));
        }
    }

    #[test]
    fn edits_in_the_middle_with_any_alphabet() {
        let mut i = TextInput::default();
        i.insert("naïve 日本");
        press(
            &mut i,
            &[KeyCode::Left, KeyCode::Backspace, KeyCode::Char('é')],
        );
        assert_eq!(i.text(), "naïve é本");
        press(
            &mut i,
            &[KeyCode::Home, KeyCode::Backspace, KeyCode::Delete],
        );
        assert_eq!(i.text(), "aïve é本");
    }

    #[test]
    fn typing_replaces_selected_text() {
        let mut i = TextInput::default();
        i.insert("old topic");
        i.select_all();
        press(&mut i, &[KeyCode::Char('n')]);
        assert_eq!(i.text(), "n");
        i.select_all();
        press(&mut i, &[KeyCode::Left, KeyCode::Char('x')]);
        assert_eq!(i.text(), "xn", "moving keeps the text");
    }

    #[test]
    fn pasted_line_breaks_become_spaces() {
        let mut i = TextInput::default();
        i.insert("black\r\nholes\n");
        assert_eq!(i.text(), "black  holes");
    }

    #[test]
    fn deletes_a_word_and_keeps_shortcuts_out() {
        let mut i = TextInput::default();
        i.insert("two words ");
        i.key(KeyEvent::new(KeyCode::Char('w'), KeyModifiers::CONTROL));
        assert_eq!(i.text(), "two ");
        assert!(!i.key(KeyEvent::new(KeyCode::Char('q'), KeyModifiers::CONTROL)));
        i.key(KeyEvent::new(
            KeyCode::Char('@'),
            KeyModifiers::CONTROL | KeyModifiers::ALT,
        ));
        assert_eq!(i.text(), "two @");
    }
}
