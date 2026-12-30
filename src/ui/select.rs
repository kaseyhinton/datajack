//! Text the learner marks with the mouse, to copy it.
//!
//! Only words count. Edges, buttons, pictures and the empty margins are never marked or copied.

use std::ops::Range;

use unicode_width::UnicodeWidthChar;

use super::doc::{DocLine, Join};

/// A line of the page and a column on it, both counted from 0.
pub type Spot = (usize, usize);

#[derive(Debug, Clone, Copy)]
pub struct Selection {
    from: Spot,
    to: Spot,
    /// A click that never moved marks nothing.
    moved: bool,
}

impl Selection {
    pub fn at(spot: Spot) -> Self {
        Selection {
            from: spot,
            to: spot,
            moved: false,
        }
    }

    pub fn is_click(&self) -> bool {
        !self.moved
    }

    pub fn drag(&mut self, to: Spot) {
        self.moved |= to != self.to;
        self.to = to;
    }

    /// The marked columns of a line.
    pub fn on(&self, line: usize, words: &Range<usize>) -> Range<usize> {
        let (first, last) = (self.from.min(self.to), self.from.max(self.to));
        if !self.moved || line < first.0 || line > last.0 {
            return 0..0;
        }
        let start = match line == first.0 {
            true => first.1.max(words.start),
            false => words.start,
        };
        let end = match line == last.0 {
            true => (last.1 + 1).min(words.end),
            false => words.end,
        };
        start..end.max(start)
    }

    /// The marked words, with the lines of a paragraph joined up again.
    pub fn text(&self, page: &[DocLine]) -> String {
        let mut out = String::new();
        for (i, line) in page.iter().enumerate() {
            let marked = self.on(i, &line.words);
            let piece = part(line, &marked);
            if !out.is_empty() {
                match line.join {
                    Join::Space if !piece.is_empty() => out.push(' '),
                    Join::Nothing | Join::Space => {}
                    // One empty line at most, however much was left out in between.
                    Join::Line if !out.ends_with("\n\n") => out.push('\n'),
                    Join::Line => {}
                }
            }
            out.push_str(piece.trim_end());
        }
        out.trim_end().to_string()
    }
}

/// The letters of a line that start inside some columns.
fn part(line: &DocLine, columns: &Range<usize>) -> String {
    let mut at = 0;
    let mut out = String::new();
    for c in line.spans.iter().flat_map(|(text, _)| text.chars()) {
        if columns.contains(&at) {
            out.push(c);
        }
        at += c.width().unwrap_or(0);
    }
    out
}
