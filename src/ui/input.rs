//! A box to type in.

use std::ops::Range;

use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use unicode_width::UnicodeWidthChar;

#[derive(Debug, Clone, Default)]
pub struct TextInput {
    chars: Vec<char>,
    cursor: usize,
    /// The next typed character replaces everything, like selected text.
    selected: bool,
    /// Whether Enter starts a new line in it.
    many_lines: bool,
}

/// More than anyone types, and enough to stop a pasted book from freezing the screen.
const MAX_CHARS: usize = 2000;
/// The same for notes, which can be long.
const MAX_NOTES: usize = 20_000;

impl TextInput {
    /// A box for text of more than one line.
    pub fn many_lines() -> Self {
        TextInput {
            many_lines: true,
            ..Self::default()
        }
    }

    pub fn has_many_lines(&self) -> bool {
        self.many_lines
    }

    fn max(&self) -> usize {
        if self.many_lines {
            MAX_NOTES
        } else {
            MAX_CHARS
        }
    }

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
        self.chars = text.chars().take(self.max()).collect();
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

    /// Adds typed or pasted text where the cursor is. In a box for one line, line breaks
    /// become spaces.
    pub fn insert(&mut self, text: &str) {
        if self.selected {
            self.clear();
        }
        let text = match self.many_lines {
            true => text.replace("\r\n", "\n").replace('\r', "\n"),
            false => text.trim_end_matches(['\r', '\n']).to_string(),
        };
        for c in text.chars() {
            if self.chars.len() >= self.max() {
                break;
            }
            let breaks = c == '\n' && self.many_lines;
            let c = if c.is_whitespace() && !breaks { ' ' } else { c };
            if breaks || !c.is_control() {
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
            KeyCode::Char('u') if ctrl && self.many_lines => {
                let start = self.line_start();
                self.chars.drain(start..self.cursor);
                self.cursor = start;
            }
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
            KeyCode::Home => self.cursor = self.line_start(),
            KeyCode::End => {
                let rest = &self.chars[self.cursor..];
                self.cursor += rest.iter().position(|c| *c == '\n').unwrap_or(rest.len());
            }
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

    /// Moves the cursor up or down a row of a box this wide. Returns false at the edge.
    pub fn move_row(&mut self, by: isize, room: usize) -> bool {
        let rows = rows(&self.chars, room);
        let here = row_of(&rows, self.cursor);
        let Some(there) = here.checked_add_signed(by).filter(|r| *r < rows.len()) else {
            return false;
        };
        let column = self.cursor - rows[here].start;
        let row = &rows[there];
        // The end of a row that runs on is the start of the next one.
        let runs_on = rows.get(there + 1).is_some_and(|n| n.start == row.end);
        let end = row.end - usize::from(runs_on && row.end > row.start);
        self.cursor = (row.start + column).min(end);
        self.selected = false;
        true
    }

    fn line_start(&self) -> usize {
        let before = &self.chars[..self.cursor];
        before.iter().rposition(|c| *c == '\n').map_or(0, |i| i + 1)
    }

    fn word_start(&self) -> usize {
        let mut at = self.cursor;
        while at > 0 && self.chars[at - 1].is_whitespace() {
            at -= 1;
        }
        while at > 0 && !self.chars[at - 1].is_whitespace() {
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

/// The rows text fills in a box this wide, as places in the text. Rows end at spaces where
/// they can.
pub fn rows(chars: &[char], room: usize) -> Vec<Range<usize>> {
    let width = |c: char| c.width().unwrap_or(0);
    let mut rows = Vec::new();
    let (mut start, mut used, mut i) = (0, 0, 0);
    // Just after the last space in the row.
    let mut gap = None;
    while let Some(&c) = chars.get(i) {
        if c == '\n' {
            rows.push(start..i);
            (start, used, gap) = (i + 1, 0, None);
        } else if used + width(c) > room && i > start {
            let cut = gap.filter(|_| c != ' ').unwrap_or(i);
            rows.push(start..cut);
            (start, gap) = (cut, None);
            used = chars[cut..i].iter().map(|c| width(*c)).sum();
            continue;
        } else {
            used += width(c);
            if c == ' ' {
                gap = Some(i + 1);
            }
        }
        i += 1;
    }
    rows.push(start..chars.len());
    rows
}

/// The row the cursor is on.
pub fn row_of(rows: &[Range<usize>], cursor: usize) -> usize {
    rows.iter().rposition(|r| r.start <= cursor).unwrap_or(0)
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
    fn notes_keep_their_lines_and_the_cursor_moves_between_them() {
        let mut i = TextInput::many_lines();
        i.insert("first line\r\nab\nthird one");
        assert_eq!(i.text(), "first line\nab\nthird one");
        assert!(i.move_row(-1, 40));
        press(&mut i, &[KeyCode::Char('!')]);
        assert!(i.move_row(-1, 40) && !i.move_row(-1, 40), "the top");
        press(&mut i, &[KeyCode::Home, KeyCode::Char('>'), KeyCode::End]);
        press(&mut i, &[KeyCode::Char('<')]);
        assert_eq!(i.text(), ">first line<\nab!\nthird one");
        i.key(KeyEvent::new(KeyCode::Char('u'), KeyModifiers::CONTROL));
        assert_eq!(i.text(), "\nab!\nthird one", "only this line");
    }

    #[test]
    fn rows_break_at_spaces_and_lose_nothing() {
        let show = |text: &str, room| -> Vec<String> {
            let chars: Vec<char> = text.chars().collect();
            let rows = rows(&chars, room);
            rows.into_iter()
                .map(|r| chars[r].iter().collect())
                .collect()
        };
        assert_eq!(show("one two three", 8), ["one two ", "three"]);
        assert_eq!(show("abcdefgh", 3), ["abc", "def", "gh"]);
        assert_eq!(show("a\n\nb", 5), ["a", "", "b"]);
        assert_eq!(show("", 5), [""]);
        assert_eq!(show("日本語", 3), ["日", "本", "語"]);
        assert_eq!(show("日", 1), ["日"], "even with no room at all");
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
