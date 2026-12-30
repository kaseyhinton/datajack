//! Movement drawn over a finished screen.
//!
//! Every effect is a plain function of how far along it is, from 0 to 1. It only changes how
//! the screen looks for a moment. What the app knows, and what keys do, never waits for it.

use std::time::{Duration, Instant};

use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::{Modifier, Style};

use super::draw::scatter;
use super::theme::Theme;

/// How much the learner wants to see moving.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Motion {
    #[default]
    Full,
    /// No effects, and an opening that lies still.
    Less,
    Off,
}

impl Motion {
    pub const ALL: [Motion; 3] = [Motion::Full, Motion::Less, Motion::Off];

    pub fn name(self) -> &'static str {
        match self {
            Motion::Full => "full",
            Motion::Less => "less",
            Motion::Off => "off",
        }
    }

    pub fn from_name(name: &str) -> Option<Motion> {
        Motion::ALL.into_iter().find(|m| m.name() == name)
    }

    pub fn title(self) -> &'static str {
        match self {
            Motion::Full => "Full",
            Motion::Less => "Less",
            Motion::Off => "Off",
        }
    }

    pub fn about(self) -> &'static str {
        match self {
            Motion::Full => "New text decodes, and screens sweep in.",
            Motion::Less => "No effects. The opening screen stays, but lies still.",
            Motion::Off => "No effects, and no opening screen.",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// New text, letter by letter out of noise.
    Decode,
    /// A message, typed out from its start.
    Type,
    /// Going deeper: the screen sinks to the next level.
    Dive,
    /// Going simpler: the screen rises.
    Rise,
    /// Another screen sweeps in.
    Switch,
    /// A right answer.
    Win,
}

impl Kind {
    pub fn lasts(self) -> Duration {
        Duration::from_millis(match self {
            Kind::Decode => 700,
            Kind::Type => 2400,
            Kind::Dive | Kind::Rise => 650,
            Kind::Switch => 280,
            Kind::Win => 900,
        })
    }
}

/// An effect under way.
pub struct Effect {
    pub kind: Kind,
    pub started: Instant,
    /// The screen as it was before.
    pub before: Option<Buffer>,
}

impl Effect {
    /// How far along it is. None once it is over.
    pub fn at(&self) -> Option<f32> {
        let t = self.started.elapsed().as_secs_f32() / self.kind.lasts().as_secs_f32();
        (t < 1.0).then_some(t)
    }
}

/// What an effect is drawn on.
pub struct Stage<'a> {
    pub buffer: &'a mut Buffer,
    /// The page, without the bars at the top and bottom.
    pub body: Rect,
    /// The rows of the page that hold new text.
    pub fresh: Rect,
    pub theme: Theme,
    /// The colour of the level in use.
    pub level: Style,
    /// The name of the level in use.
    pub level_name: String,
}

pub fn apply(kind: Kind, t: f32, before: Option<&Buffer>, stage: &mut Stage) {
    let before = before.filter(|b| b.area == stage.buffer.area);
    match kind {
        Kind::Decode => decode(t, stage),
        Kind::Type => type_out(t, stage),
        Kind::Dive => slide(t, true, before, stage),
        Kind::Rise => slide(t, false, before, stage),
        Kind::Switch => sweep(t, before, stage),
        Kind::Win => shine(t, stage),
    }
}

/// Fast at first, then settling.
fn ease(t: f32) -> f32 {
    1.0 - (1.0 - t.clamp(0.0, 1.0)).powi(3)
}

/// A number from 0 to 1 that is always the same for a spot.
fn chance(x: u16, y: u16) -> f32 {
    (scatter(x, y) % 1000) as f32 / 1000.0
}

/// Signs that stand in for a letter until it is decoded. All are one column wide.
const NOISE: [&str; 14] = [
    "0", "1", "<", ">", "/", "\\", "=", "+", "#", "%", "*", "▚", "▞", "░",
];

fn decode(t: f32, stage: &mut Stage) {
    let area = stage.fresh;
    let (noise, edge) = (stage.theme.good(), stage.theme.heading());
    let beat = (t * 16.0) as u16;
    for y in area.top()..area.bottom() {
        let down = (y - area.top()) as f32 / area.height.max(1) as f32;
        for x in area.left()..area.right() {
            let cell = &mut stage.buffer[(x, y)];
            // Spaces and the edges of boxes stay, so the shape of the page is there at once.
            let plain = cell
                .symbol()
                .chars()
                .all(|c| !c.is_whitespace() && !('\u{2500}'..='\u{25FF}').contains(&c));
            if !plain {
                continue;
            }
            let ready = 0.1 + 0.5 * down + 0.35 * chance(x, y);
            if t < ready {
                let wide = unicode_width::UnicodeWidthStr::width(cell.symbol()) != 1;
                if !wide {
                    let pick = scatter(x.wrapping_add(beat * 131), y) as usize % NOISE.len();
                    cell.set_symbol(NOISE[pick]);
                }
                cell.set_style(noise);
            } else if t < ready + 0.08 {
                cell.set_style(edge);
            }
        }
    }
}

/// Letter by letter behind a cursor, at one steady speed. The edges of boxes are there at once.
fn type_out(t: f32, stage: &mut Stage) {
    let area = stage.fresh;
    let buffer = &mut stage.buffer;
    let letters: Vec<(u16, u16)> = (area.top()..area.bottom())
        .flat_map(|y| (area.left()..area.right()).map(move |x| (x, y)))
        .filter(|at| {
            let mut signs = buffer[*at].symbol().chars();
            signs.all(|c| !c.is_whitespace() && !('\u{2500}'..='\u{25FF}').contains(&c))
        })
        .collect();
    let done = (t * letters.len() as f32) as usize;
    for (i, at) in letters.into_iter().enumerate().skip(done) {
        buffer[at].set_symbol(if i == done { "█" } else { " " });
    }
}

/// Old page, a line that names the level, new page: one long strip that slides past.
fn slide(t: f32, down: bool, before: Option<&Buffer>, stage: &mut Stage) {
    const LINE: u16 = 3;
    let body = stage.body;
    let total = body.height + LINE;
    let moved = (ease(t) * total as f32).round() as u16;
    let start = if down { moved } else { total - moved };
    let after = stage.buffer.clone();
    let (first, last) = match down {
        true => (before, Some(&after)),
        false => (Some(&after), before),
    };
    let arrow = if down { "▼" } else { "▲" };
    let sign = format!(
        "{arrow} {arrow} {arrow}  {}  {arrow} {arrow} {arrow}",
        stage.level_name
    );
    for row in 0..body.height {
        let from = start + row;
        let y = body.y + row;
        let source = if from < body.height {
            first.map(|b| (b, from))
        } else if from >= total {
            last.map(|b| (b, from - total))
        } else {
            None
        };
        for x in body.left()..body.right() {
            match source {
                Some((b, r)) => stage.buffer[(x, y)] = b[(x, body.y + r)].clone(),
                None => {
                    stage.buffer[(x, y)].reset();
                    stage.buffer[(x, y)].set_style(stage.theme.page());
                }
            }
        }
        if source.is_none() {
            let style = stage.level.add_modifier(Modifier::BOLD);
            let middle = from == body.height + LINE / 2;
            let room = body.width as usize;
            if middle {
                let gap = room.saturating_sub(sign.chars().count()) / 2;
                stage
                    .buffer
                    .set_stringn(body.x + gap as u16, y, &sign, room - gap, style);
            } else if from >= body.height && from < total {
                stage
                    .buffer
                    .set_stringn(body.x, y, "━".repeat(room), room, style);
            }
        }
    }
}

/// The new screen comes in from the left behind a bright edge.
fn sweep(t: f32, before: Option<&Buffer>, stage: &mut Stage) {
    const EDGE: [&str; 4] = ["░", "▒", "▓", "█"];
    let body = stage.body;
    let front = ease(t) * (body.width as f32 + 10.0);
    let edge = stage.theme.heading();
    for y in body.top()..body.bottom() {
        // A ragged edge looks like a signal, not a curtain.
        let here = front - 6.0 * chance(0, y);
        for x in body.left()..body.right() {
            let ahead = (x - body.x) as f32 - here;
            let cell = &mut stage.buffer[(x, y)];
            if ahead >= 0.0 {
                match before {
                    Some(b) => *cell = b[(x, y)].clone(),
                    None => {
                        cell.set_symbol(" ").set_style(stage.theme.page());
                    }
                }
            } else if ahead > -4.0 {
                cell.set_symbol(EDGE[(ahead + 4.0) as usize % 4])
                    .set_style(edge);
            }
        }
    }
}

/// A ring of light spreads over the page and leaves sparks behind it.
fn shine(t: f32, stage: &mut Stage) {
    const SPARKS: [&str; 5] = ["✦", "+", "·", "•", "*"];
    let body = stage.body;
    let (cx, cy) = (
        body.x as f32 + body.width as f32 / 2.0,
        stage.fresh.y as f32 + stage.fresh.height as f32 / 2.0,
    );
    let ring = ease(t) * (body.width as f32 / 2.0 + 12.0);
    let good = stage.theme.good().add_modifier(Modifier::BOLD);
    for y in body.top()..body.bottom() {
        for x in body.left()..body.right() {
            // A row is about as tall as two columns are wide.
            let (dx, dy) = (x as f32 - cx, (y as f32 - cy) * 2.0);
            let behind = ring - (dx * dx + dy * dy).sqrt();
            if !(0.0..10.0).contains(&behind) {
                continue;
            }
            let cell = &mut stage.buffer[(x, y)];
            if cell.symbol() != " " {
                if behind < 4.0 {
                    cell.set_style(good);
                }
            } else if chance(x, y) < 0.16 * (1.0 - t) {
                cell.set_symbol(SPARKS[scatter(y, x) as usize % SPARKS.len()]);
                cell.set_style(good);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::Colors;

    const AREA: Rect = Rect::new(0, 0, 40, 12);

    fn page(letter: &str) -> Buffer {
        let mut b = Buffer::empty(AREA);
        for y in 0..AREA.height {
            b.set_string(0, y, format!("{letter}{y} ").repeat(9), Style::new());
        }
        b
    }

    fn at(kind: Kind, t: f32, before: Option<&Buffer>) -> Buffer {
        let mut buffer = page("b");
        let mut stage = Stage {
            buffer: &mut buffer,
            body: AREA,
            fresh: AREA,
            theme: Theme::new(Colors::Full),
            level: Style::new(),
            level_name: "LEVEL 2".into(),
        };
        apply(kind, t, before, &mut stage);
        buffer
    }

    fn text(b: &Buffer) -> String {
        let row = |r: &[ratatui::buffer::Cell]| r.iter().map(|c| c.symbol()).collect::<String>();
        b.content
            .chunks(AREA.width as usize)
            .map(row)
            .collect::<Vec<_>>()
            .join("\n")
    }

    #[test]
    fn every_effect_ends_on_the_real_screen() {
        for kind in [
            Kind::Decode,
            Kind::Type,
            Kind::Dive,
            Kind::Rise,
            Kind::Switch,
        ] {
            assert_eq!(
                text(&at(kind, 1.0, Some(&page("a")))),
                text(&page("b")),
                "{kind:?}"
            );
        }
    }

    #[test]
    fn decoding_starts_as_noise_with_the_same_shape() {
        let (start, end) = (text(&at(Kind::Decode, 0.0, None)), text(&page("b")));
        assert!(!start.contains('b'));
        let gaps = |s: &str| s.chars().map(|c| c == ' ').collect::<Vec<_>>();
        assert_eq!(gaps(&start), gaps(&end));
        assert!(
            text(&at(Kind::Decode, 0.5, None)).contains('b'),
            "half way, some are clear"
        );
    }

    #[test]
    fn a_message_is_typed_from_its_start() {
        let half = text(&at(Kind::Type, 0.5, None));
        let end = text(&page("b"));
        let typed = half.split('█').next().unwrap();
        assert!(typed.len() > 100 && end.starts_with(typed));
        assert!(half.ends_with(' ') && !half.contains("b11"));
    }

    #[test]
    fn diving_moves_the_page_up_and_rising_moves_it_down() {
        let old = page("a");
        let dive = text(&at(Kind::Dive, 0.2, Some(&old)));
        // The old top has gone off the top, and the level's name comes from below.
        assert!(!dive.contains("a0 ") && dive.contains("a11"));
        assert!(dive.contains("▼  LEVEL 2  ▼"));
        let rise = text(&at(Kind::Rise, 0.2, Some(&old)));
        assert!(rise.contains("a0 ") && !rise.contains("a11"));
        assert!(rise.contains("▲  LEVEL 2  ▲"));
    }

    #[test]
    fn a_window_that_changed_size_part_way_does_no_harm() {
        let other = Buffer::empty(Rect::new(0, 0, 10, 3));
        for kind in [
            Kind::Decode,
            Kind::Dive,
            Kind::Rise,
            Kind::Switch,
            Kind::Win,
            Kind::Type,
        ] {
            for t in [0.0, 0.3, 0.99] {
                at(kind, t, Some(&other));
                at(kind, t, None);
            }
        }
    }
}
