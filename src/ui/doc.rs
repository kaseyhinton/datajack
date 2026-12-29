//! Lays a screen out as lines that fit any width, and remembers where each action is.

use std::ops::Range;

use ratatui::style::{Modifier, Style};
use unicode_width::{UnicodeWidthChar, UnicodeWidthStr};

use super::app::Act;
use super::input::TextInput;
use super::theme::Theme;

#[derive(Debug, Clone, Default)]
pub struct DocLine {
    pub spans: Vec<(String, Style)>,
}

pub struct Doc {
    pub theme: Theme,
    width: usize,
    focus: Act,
    pub lines: Vec<DocLine>,
    /// Which lines each action is on.
    pub spots: Vec<(Act, Range<usize>)>,
    /// The line to show at the top when new content arrives.
    pub anchor: usize,
    /// The lines that decode when they are new.
    pub fresh: Range<usize>,
    card: Option<Style>,
    /// A mark down the left side of whatever is being added.
    edge: Option<(&'static str, Style)>,
}

/// Something to press.
pub struct Button {
    pub act: Act,
    pub label: String,
    pub key: Option<char>,
}

impl Doc {
    pub fn new(theme: Theme, width: usize, focus: Act) -> Self {
        Doc {
            theme,
            width: width.max(8),
            focus,
            lines: Vec::new(),
            spots: Vec::new(),
            anchor: 0,
            fresh: 0..0,
            card: None,
            edge: None,
        }
    }

    /// The room for text on a line.
    pub fn inner(&self) -> usize {
        if self.card.is_some() {
            self.width - 4
        } else if self.edge.is_some() {
            self.width - 2
        } else {
            self.width
        }
    }

    pub fn push(&mut self, mut spans: Vec<(String, Style)>) {
        if let Some(border) = self.card {
            let used: usize = spans.iter().map(|(s, _)| s.width()).sum();
            let gap = self.inner().saturating_sub(used);
            spans.insert(0, ("┃ ".into(), border));
            spans.push((" ".repeat(gap), Style::new()));
            spans.push((" ┃".into(), border));
            self.on_panel(&mut spans);
        } else if let Some((mark, style)) = self.edge {
            spans.insert(0, (format!("{mark} "), style));
        }
        self.lines.push(DocLine { spans });
    }

    /// Lays the panel under everything that has no background of its own.
    fn on_panel(&self, spans: &mut [(String, Style)]) {
        for (_, style) in spans {
            if style.bg.is_none() {
                *style = style.patch(self.theme.panel());
            }
        }
    }

    /// The name of a screen, a topic or a book.
    pub fn title(&mut self, text: &str, style: Style) {
        self.marked("▓▒░ ", style, text, style.add_modifier(Modifier::BOLD));
    }

    /// Marks everything `fill` adds with an edge down the left side.
    pub fn edged(&mut self, mark: &'static str, style: Style, fill: impl FnOnce(&mut Doc)) {
        self.edge = Some((mark, style));
        fill(self);
        self.edge = None;
    }

    /// Everything `fill` adds is what the learner has not seen yet.
    pub fn new_text(&mut self, fill: impl FnOnce(&mut Doc)) {
        let start = self.lines.len();
        fill(self);
        self.fresh = start..self.lines.len();
    }

    pub fn blank(&mut self) {
        self.push(Vec::new());
    }

    pub fn styled(&mut self, text: &str, style: Style) {
        for line in wrap(text, self.inner()) {
            self.push(vec![(line, style)]);
        }
    }

    pub fn heading(&mut self, text: &str) {
        self.styled(text, self.theme.heading());
    }

    /// Text to read.
    pub fn text(&mut self, text: &str) {
        self.styled(text, self.theme.text());
    }

    /// A label, or a quiet note.
    pub fn note(&mut self, text: &str) {
        self.styled(text, self.theme.dim());
    }

    /// Text after a marker, with later lines lined up under the first.
    pub fn marked(&mut self, marker: &str, marker_style: Style, text: &str, style: Style) {
        let indent = marker.width();
        for (i, line) in wrap(text, self.inner().saturating_sub(indent))
            .into_iter()
            .enumerate()
        {
            let lead = if i == 0 {
                marker.to_string()
            } else {
                " ".repeat(indent)
            };
            self.push(vec![(lead, marker_style), (line, style)]);
        }
    }

    /// Draws a box around whatever `fill` adds.
    pub fn card(&mut self, title: &str, border: Style, fill: impl FnOnce(&mut Doc)) {
        let title: String = clip(title, self.width.saturating_sub(8));
        let rest = self.width.saturating_sub(title.width() + 7);
        // The colour of quiet edges is too faint for words.
        let name = if border == self.theme.line() {
            self.theme.text()
        } else {
            border
        };
        let mut top = vec![
            ("┏━┫".to_string(), border),
            (format!(" {title} "), name.add_modifier(Modifier::BOLD)),
            (format!("┣{}┓", "━".repeat(rest)), border),
        ];
        self.on_panel(&mut top);
        self.push(top);
        self.card = Some(border);
        fill(self);
        self.card = None;
        let mut end = vec![(format!("┗{}┛", "━".repeat(self.width - 2)), border)];
        self.on_panel(&mut end);
        self.push(end);
    }

    /// Things to press, side by side, on as many lines as they need.
    pub fn buttons(&mut self, buttons: &[Button]) {
        let mut row: Vec<(String, Style)> = Vec::new();
        let mut used = 0;
        let mut acts = Vec::new();
        for b in buttons {
            let focused = b.act == self.focus;
            let mark = if focused { "►" } else { " " };
            let text = match b.key {
                Some(k) => format!("{mark}[{k}] {} ", b.label),
                None => format!("{mark}[ {} ] ", b.label),
            };
            let text = clip(&text, self.inner());
            if used > 0 && used + 1 + text.width() > self.inner() {
                self.button_row(&mut row, &mut acts);
                used = 0;
            }
            if used > 0 {
                row.push((" ".into(), Style::new()));
                used += 1;
            }
            used += text.width();
            row.push((
                text,
                if focused {
                    self.theme.focus()
                } else {
                    self.theme.chip()
                },
            ));
            acts.push(b.act);
        }
        self.button_row(&mut row, &mut acts);
    }

    fn button_row(&mut self, row: &mut Vec<(String, Style)>, acts: &mut Vec<Act>) {
        if row.is_empty() {
            return;
        }
        let at = self.lines.len();
        self.push(std::mem::take(row));
        self.spots.extend(acts.drain(..).map(|a| (a, at..at + 1)));
    }

    /// One of a list: a title, and a line about it.
    pub fn item(&mut self, act: Act, title: &str, about: &str, color: Style) {
        let start = self.lines.len();
        if act == self.focus {
            let room = self.inner();
            let text = clip(&format!("► {title}"), room);
            let gap = " ".repeat(room.saturating_sub(text.width()));
            self.push(vec![(text + &gap, self.theme.focus())]);
        } else {
            self.marked("  ", color, title, color.add_modifier(Modifier::BOLD));
        }
        if !about.is_empty() {
            self.marked("    ", color, about, self.theme.text());
        }
        self.spots.push((act, start..self.lines.len()));
        self.blank();
    }

    /// One line of a close-packed list.
    pub fn row(&mut self, act: Act, text: &str, style: Style) {
        let start = self.lines.len();
        let room = self.inner().saturating_sub(2);
        if act == self.focus {
            let text = clip(text, room);
            let gap = " ".repeat(room.saturating_sub(text.width()));
            self.push(vec![(format!("► {text}{gap}"), self.theme.focus())]);
        } else {
            self.push(vec![("  ".into(), style), (clip(text, room), style)]);
        }
        self.spots.push((act, start..self.lines.len()));
    }

    /// A web page: its name, with its address underneath.
    pub fn link(&mut self, act: Act, key: Option<char>, name: &str, url: &str) {
        let start = self.lines.len();
        let focused = act == self.focus;
        let mark = if focused { "►" } else { " " };
        let lead = key.map_or(format!("{mark}    "), |k| format!("{mark}[{k}] "));
        let action = self.theme.action();
        let style = if focused {
            self.theme.focus()
        } else {
            self.theme.text()
        };
        self.marked(&lead, action, name, style);
        self.marked(
            "     ",
            action,
            &clip(url, self.inner().saturating_sub(5)),
            self.theme.dim(),
        );
        self.spots.push((act, start..self.lines.len()));
    }

    /// A box to type in. `key` is the letter that moves here from elsewhere on the screen.
    pub fn input(
        &mut self,
        act: Act,
        key: Option<char>,
        label: &str,
        input: &TextInput,
        hint: &str,
    ) {
        let focused = act == self.focus;
        let label = match key {
            Some(key) if !focused => format!("[{key}] {label}"),
            _ => label.to_string(),
        };
        let start = self.lines.len();
        self.styled(
            &label,
            if focused {
                self.theme.heading()
            } else {
                self.theme.dim()
            },
        );

        let room = self.inner().saturating_sub(4).max(1);
        let border = if focused {
            self.theme.heading()
        } else {
            self.theme.line()
        };
        // A heavy box is the one being typed in, for terminals with few colours.
        let [tl, tr, bl, br, across, down] = if focused {
            ["┏", "┓", "┗", "┛", "━", "┃"]
        } else {
            ["┌", "┐", "└", "┘", "─", "│"]
        };
        let bar = |l: &str, r: &str| vec![(format!("{l}{}{r}", across.repeat(room + 2)), border)];
        self.push(bar(tl, tr));

        let mut chars: Vec<char> = input.text().chars().collect();
        let showing_hint = chars.is_empty() && !focused;
        if showing_hint {
            chars = clip(hint, room).chars().collect();
        }
        if focused {
            chars.push(' ');
        }
        let mut rows: Vec<Vec<(String, Style)>> = vec![Vec::new()];
        let mut used = 0;
        for (i, c) in chars.iter().enumerate() {
            let w = c.width().unwrap_or(0);
            if used + w > room {
                rows.push(Vec::new());
                used = 0;
            }
            used += w;
            let style = if showing_hint {
                self.theme.dim()
            } else if focused && (i == input.cursor() || input.is_selected()) {
                self.theme.text().add_modifier(Modifier::REVERSED)
            } else {
                self.theme.text()
            };
            let row = rows.last_mut().unwrap();
            match row.last_mut() {
                Some((text, s)) if *s == style => text.push(*c),
                _ => row.push((c.to_string(), style)),
            }
        }
        for mut row in rows {
            let used: usize = row.iter().map(|(s, _)| s.width()).sum();
            row.insert(0, (format!("{down} "), border));
            row.push((" ".repeat(room.saturating_sub(used)), Style::new()));
            row.push((format!(" {down}"), border));
            self.push(row);
        }
        self.push(bar(bl, br));
        self.spots.push((act, start..self.lines.len()));
    }

    pub fn spot(&self, act: Act) -> Option<Range<usize>> {
        self.spots
            .iter()
            .find(|(a, _)| *a == act)
            .map(|(_, r)| r.clone())
    }
}

/// Cuts text to a width.
pub fn clip(text: &str, width: usize) -> String {
    if text.width() <= width {
        return text.to_string();
    }
    let mut out = String::new();
    let mut used = 1;
    for c in text.chars() {
        used += c.width().unwrap_or(0);
        if used > width {
            break;
        }
        out.push(c);
    }
    if width > 0 {
        out.push('…');
    }
    out
}

/// Breaks text into lines at spaces. Words that are too long are split.
/// Spaces at the start of a line are kept, so code stays lined up.
pub fn wrap(text: &str, width: usize) -> Vec<String> {
    let width = width.max(1);
    let mut lines = Vec::new();
    for source in text.lines() {
        let indent: String = source
            .chars()
            .take_while(|c| *c == ' ')
            .take(width / 2)
            .collect();
        let mut line = indent.clone();
        let mut used = indent.width();
        let mut empty = true;
        for word in source.split_whitespace() {
            let w = word.width();
            if !empty && used + 1 + w <= width {
                line.push(' ');
                line.push_str(word);
                used += 1 + w;
                continue;
            }
            if !empty {
                lines.push(std::mem::replace(&mut line, indent.clone()));
                used = indent.width();
            }
            empty = false;
            if used + w <= width {
                line.push_str(word);
                used += w;
                continue;
            }
            for c in word.chars() {
                let w = c.width().unwrap_or(0);
                if used + w > width && used > indent.width() {
                    lines.push(std::mem::replace(&mut line, indent.clone()));
                    used = indent.width();
                }
                line.push(c);
                used += w;
            }
        }
        lines.push(line);
    }
    lines
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wraps_at_words_and_splits_long_ones() {
        assert_eq!(wrap("a bb ccc dddd", 5), ["a bb", "ccc", "dddd"]);
        assert_eq!(wrap("abcdefgh ij", 3), ["abc", "def", "gh", "ij"]);
        assert_eq!(wrap("one\n\ntwo", 9), ["one", "", "two"]);
        assert_eq!(wrap("  if x: go on", 8), ["  if x:", "  go on"]);
    }

    #[test]
    fn wide_letters_count_double() {
        for line in wrap("日本語の文章はスペースがありません", 7) {
            assert!(line.width() <= 7, "{line}");
        }
        assert_eq!(clip("日本語", 5), "日本…");
    }
}
