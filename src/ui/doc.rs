//! Lays a screen out as lines that fit any width, and remembers where each action is.

use std::ops::Range;

use ratatui::style::{Modifier, Style};
use unicode_width::{UnicodeWidthChar, UnicodeWidthStr};

use super::app::Act;
use super::input::{TextInput, row_of, rows};
use super::theme::Theme;

#[derive(Debug, Clone, Default)]
pub struct DocLine {
    pub spans: Vec<(String, Style)>,
    /// The columns that hold words, which can be marked and copied.
    pub words: Range<usize>,
    pub join: Join,
}

impl DocLine {
    /// Whether nothing is written on it, apart from edges.
    fn is_empty(&self) -> bool {
        let mut marks = self.spans.iter().flat_map(|(text, _)| text.chars());
        marks.all(|c| matches!(c, ' ' | '┃'))
    }
}

/// How a line goes on from the one above it, for copying.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Join {
    /// It is a line of its own.
    #[default]
    Line,
    /// It is the same paragraph.
    Space,
    /// It is the same word.
    Nothing,
}

/// The room for text in a box to type in, on a page this wide.
pub fn box_room(width: usize) -> usize {
    // Two edges, a gap beside each, and one more column for the cursor.
    width.saturating_sub(5).max(1)
}

pub struct Doc {
    pub theme: Theme,
    width: usize,
    focus: Act,
    pub lines: Vec<DocLine>,
    /// Where each action is.
    pub spots: Vec<Target>,
    /// The line to show at the top when new content arrives.
    pub anchor: usize,
    /// The line of the newest answer to a follow-up question.
    pub latest: Option<usize>,
    /// The line the cursor is on, in the box being typed in.
    pub caret: Option<usize>,
    /// The lines that decode when they are new.
    pub fresh: Range<usize>,
    card: Option<Style>,
    /// A mark down the left side of whatever is being added.
    edge: Option<(&'static str, Style)>,
    /// Whether the window is tall enough for empty lines that are only there to look calm.
    roomy: bool,
}

/// Where something to press is: its lines, and its columns.
pub struct Target {
    pub act: Act,
    lines: Range<usize>,
    columns: Range<usize>,
}

impl Target {
    /// Something that takes up whole lines.
    fn wide(act: Act, lines: Range<usize>) -> Self {
        Target {
            act,
            lines,
            columns: 0..usize::MAX,
        }
    }

    /// The first line it is on.
    pub fn line(&self) -> usize {
        self.lines.start
    }

    pub fn is_at(&self, (line, column): (usize, usize)) -> bool {
        self.lines.contains(&line) && self.columns.contains(&column)
    }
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
            latest: None,
            caret: None,
            fresh: 0..0,
            card: None,
            edge: None,
            roomy: false,
        }
    }

    /// Spaces things out if the page has this many lines in sight.
    pub fn spaced_for(mut self, height: usize) -> Self {
        self.roomy = height >= 26;
        self
    }

    /// An empty line around something, where there is room for it.
    pub fn pad(&mut self) {
        if self.roomy {
            self.blank();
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

    /// Adds a line of words.
    pub fn push(&mut self, spans: Vec<(String, Style)>) {
        self.push_words(spans, 0, Join::Line);
    }

    /// Adds a line that is only there for show, so it cannot be marked or copied.
    pub fn push_plain(&mut self, spans: Vec<(String, Style)>) {
        self.push_words(spans, usize::MAX, Join::Line);
    }

    /// Adds a line whose words start after `skip` columns.
    fn push_words(&mut self, mut spans: Vec<(String, Style)>, skip: usize, join: Join) {
        let text: String = spans.iter().map(|(s, _)| s.as_str()).collect();
        let end = text.trim_end().width();
        let framed = self.card.is_some() || self.edge.is_some();
        let shift = if framed { 2 } else { 0 };
        let words = match skip < end {
            true => skip + shift..end + shift,
            false => 0..0,
        };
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
        self.lines.push(DocLine { spans, words, join });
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
        self.led("▓▒░ ", style, text, style.add_modifier(Modifier::BOLD));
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
        for (line, join) in wrap_joined(text, self.inner()) {
            self.push_words(vec![(line, style)], 0, join);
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
        let skip = match marker.trim().is_empty() {
            true => marker.width(),
            false => 0,
        };
        self.after_marker(marker, marker_style, text, style, skip);
    }

    /// The same, with a marker that is only there for show.
    fn led(&mut self, marker: &str, marker_style: Style, text: &str, style: Style) {
        self.after_marker(marker, marker_style, text, style, marker.width());
    }

    fn after_marker(
        &mut self,
        marker: &str,
        marker_style: Style,
        text: &str,
        style: Style,
        skip: usize,
    ) {
        let indent = marker.width();
        let room = self.inner().saturating_sub(indent);
        for (i, (line, join)) in wrap_joined(text, room).into_iter().enumerate() {
            let lead = if i == 0 {
                marker.to_string()
            } else {
                " ".repeat(indent)
            };
            let skip = if i == 0 { skip } else { indent };
            self.push_words(vec![(lead, marker_style), (line, style)], skip, join);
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
        self.push_plain(top);
        if let Some(line) = self.lines.last_mut() {
            line.words = 4..4 + title.width();
        }
        self.card = Some(border);
        self.pad();
        fill(self);
        // A list ends with an empty line of its own.
        if !self.lines.last().is_some_and(DocLine::is_empty) {
            self.pad();
        }
        self.card = None;
        let mut end = vec![(format!("┗{}┛", "━".repeat(self.width - 2)), border)];
        self.on_panel(&mut end);
        self.push_plain(end);
    }

    /// Things to press, side by side, on as many lines as they need.
    pub fn buttons(&mut self, buttons: &[Button]) {
        let mut row: Vec<(String, Style)> = Vec::new();
        let mut used = 0;
        let mut acts = Vec::new();
        for b in buttons {
            let focused = b.act == self.focus;
            let mark = if focused { "►" } else { " " };
            let lead = b
                .key
                .map_or(format!("{mark}[ "), |k| format!("{mark}[{k}] "));
            let end = if b.key.is_some() { " " } else { " ] " };
            let text = format!("{lead}{}{end}", b.label);
            let text = clip(&text, self.inner());
            if used > 0 && used + 1 + text.width() > self.inner() {
                self.button_row(&mut row, &mut acts);
                used = 0;
            }
            if used > 0 {
                row.push((" ".into(), Style::new()));
                used += 1;
            }
            let text_width = text.width();
            used += text_width;
            if focused {
                row.push((text, self.theme.focus()));
            } else {
                // The key stands out, and the words are as easy to read as any others.
                let (key, words) = text.split_at_checked(lead.len()).unwrap_or((&text, ""));
                row.push((key.to_string(), self.theme.chip()));
                row.push((words.to_string(), self.theme.chip_text()));
            }
            acts.push((b.act, used - text_width..used));
        }
        self.button_row(&mut row, &mut acts);
    }

    fn button_row(&mut self, row: &mut Vec<(String, Style)>, acts: &mut Vec<(Act, Range<usize>)>) {
        if row.is_empty() {
            return;
        }
        let at = self.lines.len();
        self.push_plain(std::mem::take(row));
        let framed = self.card.is_some() || self.edge.is_some();
        let shift = if framed { 2 } else { 0 };
        self.spots.extend(acts.drain(..).map(|(act, x)| Target {
            act,
            lines: at..at + 1,
            columns: x.start + shift..x.end + shift,
        }));
    }

    /// The head of a section that can be folded away. `about` says what is in it while it is.
    pub fn fold(&mut self, act: Act, open: bool, title: &str, style: Style, about: &str) {
        let start = self.lines.len();
        let focused = act == self.focus;
        let mark = if focused { "►" } else { " " };
        let lead = format!("{mark}[{}] ", if open { "-" } else { "+" });
        let action = self.theme.action();
        let style = match focused {
            true => self.theme.focus(),
            false => style.add_modifier(Modifier::BOLD),
        };
        self.led(&lead, action, title, style);
        if !open {
            self.led("     ", action, about, self.theme.dim());
        }
        self.spots.push(Target::wide(act, start..self.lines.len()));
    }

    /// One of a list: a title, and a line about it.
    pub fn item(&mut self, act: Act, title: &str, about: &str, color: Style) {
        let start = self.lines.len();
        if act == self.focus {
            let room = self.inner();
            let text = clip(&format!("► {title}"), room);
            let gap = " ".repeat(room.saturating_sub(text.width()));
            self.push_words(vec![(text + &gap, self.theme.focus())], 2, Join::Line);
        } else {
            self.led("  ", color, title, color.add_modifier(Modifier::BOLD));
        }
        if !about.is_empty() {
            self.marked("    ", color, about, self.theme.text());
        }
        self.spots.push(Target::wide(act, start..self.lines.len()));
        self.blank();
    }

    /// A few choices, each on one line if every one of them fits, or else as a list of items.
    pub fn choices(&mut self, choices: &[(Act, String, &str, Style)]) {
        let names = choices.iter().map(|c| c.1.width()).max().unwrap_or(0);
        let about = choices.iter().map(|c| c.2.width()).max().unwrap_or(0);
        if 2 + names + 2 + about > self.inner() {
            for (act, name, about, color) in choices {
                self.item(*act, name, about, *color);
            }
            return;
        }
        for (act, name, about, color) in choices {
            let start = self.lines.len();
            let gap = " ".repeat(names + 2 - name.width());
            let line = if *act == self.focus {
                let rest = " ".repeat(self.inner() - 4 - names - about.width());
                let text = format!("► {name}{gap}{about}{rest}");
                vec![(text, self.theme.focus())]
            } else {
                let bold = color.add_modifier(Modifier::BOLD);
                let name = format!("  {name}{gap}");
                vec![(name, bold), (about.to_string(), self.theme.text())]
            };
            self.push_words(line, 2, Join::Line);
            self.spots.push(Target::wide(*act, start..start + 1));
        }
        self.blank();
    }

    /// Gives one mark a colour of its own, in every line from `start` on.
    pub fn light(&mut self, start: usize, mark: char, lit: Style) {
        for line in &mut self.lines[start..] {
            let mut spans: Vec<(String, Style)> = Vec::new();
            for (text, style) in line.spans.drain(..) {
                for c in text.chars() {
                    let style = if c == mark { lit } else { style };
                    match spans.last_mut() {
                        Some((text, s)) if *s == style => text.push(c),
                        _ => spans.push((c.to_string(), style)),
                    }
                }
            }
            line.spans = spans;
        }
    }

    /// One line of a close-packed list.
    pub fn row(&mut self, act: Act, text: &str, style: Style) {
        let start = self.lines.len();
        let room = self.inner().saturating_sub(2);
        if act == self.focus {
            let text = clip(text, room);
            let gap = " ".repeat(room.saturating_sub(text.width()));
            let line = vec![(format!("► {text}{gap}"), self.theme.focus())];
            self.push_words(line, 2, Join::Line);
        } else {
            let line = vec![("  ".into(), style), (clip(text, room), style)];
            self.push_words(line, 2, Join::Line);
        }
        self.spots.push(Target::wide(act, start..self.lines.len()));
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
        self.led(&lead, action, name, style);
        self.marked(
            "     ",
            action,
            &clip(url, self.inner().saturating_sub(5)),
            self.theme.dim(),
        );
        self.spots.push(Target::wide(act, start..self.lines.len()));
    }

    /// A box to type in, with a label above it unless that is empty. `key` is the letter that
    /// moves here from elsewhere on the screen.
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
        if !label.is_empty() {
            let style = match focused {
                true => self.theme.heading(),
                false => self.theme.dim(),
            };
            self.styled(&label, style);
        }

        let room = box_room(self.inner());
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
        let bar = |l: &str, r: &str| vec![(format!("{l}{}{r}", across.repeat(room + 3)), border)];
        self.push_plain(bar(tl, tr));

        let mut chars: Vec<char> = input.text().chars().collect();
        let showing_hint = chars.is_empty() && !focused;
        if showing_hint {
            chars = clip(hint, room).chars().collect();
        }
        let mut rows = rows(&chars, room);
        let cursor = focused.then(|| (row_of(&rows, input.cursor()), input.cursor()));
        // Notes look like a page to write on, even while empty.
        while input.has_many_lines() && rows.len() < 3 {
            rows.push(chars.len()..chars.len());
        }
        let plain = match showing_hint {
            true => self.theme.dim(),
            false => self.theme.text(),
        };
        let marked = self.theme.text().add_modifier(Modifier::REVERSED);
        let mut join = Join::Line;
        for (i, row) in rows.into_iter().enumerate() {
            let caret = cursor.filter(|(r, _)| *r == i).map(|(_, at)| at);
            if caret.is_some() {
                self.caret = Some(self.lines.len());
            }
            let mut spans = vec![(format!("{down} "), border)];
            let mut used = 0;
            let mut put = |c: char, style: Style| {
                used += c.width().unwrap_or(0);
                match spans.last_mut() {
                    Some((text, s)) if *s == style => text.push(c),
                    _ => spans.push((c.to_string(), style)),
                }
            };
            for at in row.clone() {
                let lit = focused && (caret == Some(at) || input.is_selected());
                put(chars[at], if lit { marked } else { plain });
            }
            if caret == Some(row.end) {
                put(' ', marked);
            }
            spans.push((" ".repeat((room + 1).saturating_sub(used)), Style::new()));
            spans.push((format!(" {down}"), border));
            self.push_plain(spans);
            let text: String = chars[row.clone()].iter().collect();
            let shift = if self.card.is_some() || self.edge.is_some() {
                4
            } else {
                2
            };
            if let Some(line) = self.lines.last_mut() {
                line.join = join;
                if !showing_hint && !text.trim().is_empty() {
                    line.words = shift..shift + text.trim_end().width();
                }
            }
            join = match (chars.get(row.end), text.ends_with(' ')) {
                (Some('\n') | None, _) => Join::Line,
                (_, true) => Join::Space,
                (_, false) => Join::Nothing,
            };
        }
        self.push_plain(bar(bl, br));
        self.spots.push(Target::wide(act, start..self.lines.len()));
    }

    pub fn spot(&self, act: Act) -> Option<Range<usize>> {
        self.spots
            .iter()
            .find(|t| t.act == act)
            .map(|t| t.lines.clone())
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

#[cfg(test)]
fn wrap(text: &str, width: usize) -> Vec<String> {
    let lines = wrap_joined(text, width);
    lines.into_iter().map(|(line, _)| line).collect()
}

/// Breaks text into lines at spaces, and says how each one goes on from the one before.
/// Words that are too long are split. Spaces at the start of a line are kept, so code stays
/// lined up.
fn wrap_joined(text: &str, width: usize) -> Vec<(String, Join)> {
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
        let mut join = Join::Line;
        for word in source.split_whitespace() {
            let w = word.width();
            if !empty && used + 1 + w <= width {
                line.push(' ');
                line.push_str(word);
                used += 1 + w;
                continue;
            }
            if !empty {
                lines.push((std::mem::replace(&mut line, indent.clone()), join));
                (used, join) = (indent.width(), Join::Space);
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
                    lines.push((std::mem::replace(&mut line, indent.clone()), join));
                    (used, join) = (indent.width(), Join::Nothing);
                }
                line.push(c);
                used += w;
            }
        }
        lines.push((line, join));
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
