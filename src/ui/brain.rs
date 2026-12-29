//! The picture shown while Claude works: a brain whose cells light up.

use std::sync::OnceLock;

use ratatui::style::{Modifier, Style};

use super::draw::scatter;
use super::theme::Theme;

/// The picture's size in columns and rows. Each holds 2 by 4 dots.
pub const WIDTH: usize = 44;
pub const HEIGHT: usize = 11;
const DOTS: (f32, f32) = ((WIDTH * 2) as f32, (HEIGHT * 4) as f32);

/// The outline, seen from the side: big folded part, small lower part at the back, and stem.
const OUTLINE: [(f32, f32); 26] = [
    (0.10, 0.60),
    (0.04, 0.47),
    (0.06, 0.32),
    (0.14, 0.18),
    (0.26, 0.08),
    (0.40, 0.02),
    (0.55, 0.02),
    (0.70, 0.07),
    (0.83, 0.17),
    (0.92, 0.31),
    (0.95, 0.46),
    (0.91, 0.58),
    (0.86, 0.62),
    (0.89, 0.71),
    (0.84, 0.81),
    (0.73, 0.83),
    (0.64, 0.76),
    (0.63, 0.86),
    (0.60, 0.99),
    (0.53, 0.99),
    (0.53, 0.84),
    (0.50, 0.73),
    (0.41, 0.74),
    (0.32, 0.81),
    (0.20, 0.79),
    (0.14, 0.70),
];

/// One turn of a signal along a link, in seconds.
const TURN: f32 = 2.4;

struct Brain {
    outline: Vec<[f32; 2]>,
    cells: Vec<[f32; 2]>,
    links: Vec<(usize, usize)>,
}

fn brain() -> &'static Brain {
    static BRAIN: OnceLock<Brain> = OnceLock::new();
    BRAIN.get_or_init(|| {
        let at = |(x, y): (f32, f32)| [x * (DOTS.0 - 1.0), y * (DOTS.1 - 1.0)];
        let corners: Vec<[f32; 2]> = OUTLINE.into_iter().map(at).collect();
        let mut outline = Vec::new();
        for i in 0..corners.len() {
            outline.extend(line(corners[i], corners[(i + 1) % corners.len()]));
        }
        // A loose grid of cells, each nudged a little, kept if it is well inside.
        let mut cells: Vec<[f32; 2]> = Vec::new();
        for row in 0..6u16 {
            for col in 0..10u16 {
                let nudge = |n: u32| (n % 100) as f32 / 100.0 - 0.5;
                let x = (col as f32 + 0.5 + 0.7 * nudge(scatter(col, row))) / 10.0;
                let y = (row as f32 + 0.5 + 0.6 * nudge(scatter(row + 50, col))) / 6.0;
                let spot = at((x, y));
                let clear = corners
                    .iter()
                    .zip(corners.iter().cycle().skip(1))
                    .flat_map(|(a, b)| line(*a, *b))
                    .all(|d| distance(d, spot) > 4.0);
                if inside(&corners, spot) && clear {
                    cells.push(spot);
                }
            }
        }
        // Each cell is linked to its two nearest that come later, so no link is there twice.
        let mut links = Vec::new();
        for (i, cell) in cells.iter().enumerate() {
            let mut near: Vec<usize> = (i + 1..cells.len()).collect();
            near.sort_by(|a, b| distance(*cell, cells[*a]).total_cmp(&distance(*cell, cells[*b])));
            let close = near
                .into_iter()
                .filter(|j| distance(*cell, cells[*j]) < 24.0);
            links.extend(close.take(2).map(|j| (i, j)));
        }
        Brain {
            outline,
            cells,
            links,
        }
    })
}

fn distance(a: [f32; 2], b: [f32; 2]) -> f32 {
    ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2)).sqrt()
}

/// The dots of a straight line.
fn line(a: [f32; 2], b: [f32; 2]) -> impl Iterator<Item = [f32; 2]> {
    let steps = distance(a, b).ceil().max(1.0) as usize;
    (0..=steps).map(move |i| {
        let t = i as f32 / steps as f32;
        [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t]
    })
}

fn inside(corners: &[[f32; 2]], p: [f32; 2]) -> bool {
    let mut odd = false;
    for (a, b) in corners.iter().zip(corners.iter().cycle().skip(1)) {
        let crosses = (a[1] > p[1]) != (b[1] > p[1]);
        if crosses && p[0] < (b[0] - a[0]) * (p[1] - a[1]) / (b[1] - a[1]) + a[0] {
            odd = !odd;
        }
    }
    odd
}

/// Where a link's signal is at a moment: from 0 to 1 along it, or None while it rests.
fn signal(link: usize, seconds: f32) -> Option<f32> {
    let offset = (scatter(link as u16, 7) % 100) as f32 / 100.0;
    let turn = (seconds / TURN + offset).fract();
    (turn < 0.4).then_some(turn / 0.4)
}

/// The picture at a moment. None is a still picture with every cell asleep.
pub fn picture(theme: &Theme, color: Style, seconds: Option<f32>) -> Vec<Vec<(String, Style)>> {
    let brain = brain();
    // For each spot: its dots, and how strongly it is lit. The strongest wins.
    let mut dots = [[0u8; WIDTH]; HEIGHT];
    let mut power = [[0u8; WIDTH]; HEIGHT];
    let mut plot = |[x, y]: [f32; 2], strength: u8| {
        let (x, y) = (x.max(0.0) as usize, y.max(0.0) as usize);
        let (col, row) = ((x / 2).min(WIDTH - 1), (y / 4).min(HEIGHT - 1));
        const BITS: [[u8; 2]; 4] = [[0x01, 0x08], [0x02, 0x10], [0x04, 0x20], [0x40, 0x80]];
        dots[row][col] |= BITS[y % 4][x % 2];
        power[row][col] = power[row][col].max(strength);
    };
    let mut lit = vec![false; brain.cells.len()];
    for (i, &(a, b)) in brain.links.iter().enumerate() {
        let (from, to) = (brain.cells[a], brain.cells[b]);
        let now = seconds.and_then(|s| signal(i, s));
        for dot in line(from, to) {
            let along = distance(from, dot) / distance(from, to);
            let hot = now.is_some_and(|p| (p - along).abs() < 0.22);
            plot(dot, if hot { 2 } else { 0 });
        }
        if let Some(p) = now {
            lit[a] |= p < 0.35;
            lit[b] |= p > 0.7;
        }
    }
    brain.outline.iter().for_each(|d| plot(*d, 1));

    let mut marks = vec![[None; WIDTH]; HEIGHT];
    for (cell, lit) in brain.cells.iter().zip(&lit) {
        marks[cell[1] as usize / 4][cell[0] as usize / 2] = Some(*lit);
    }
    let bright = theme.text().add_modifier(Modifier::BOLD);
    let mut rows = Vec::new();
    for y in 0..HEIGHT {
        let mut row: Vec<(String, Style)> = Vec::new();
        for x in 0..WIDTH {
            let (mark, style) = match (marks[y][x], power[y][x]) {
                (Some(true), _) => ('●', bright),
                (Some(false), _) => ('○', theme.line()),
                (None, 2) => (braille(dots[y][x]), color),
                (None, 1) => (braille(dots[y][x]), theme.action()),
                _ if dots[y][x] == 0 => (' ', Style::new()),
                _ => (braille(dots[y][x]), theme.faint()),
            };
            match row.last_mut() {
                Some((text, s)) if *s == style => text.push(mark),
                _ => row.push((mark.into(), style)),
            }
        }
        rows.push(row);
    }
    rows
}

fn braille(dots: u8) -> char {
    char::from_u32(0x2800 + dots as u32).unwrap_or(' ')
}

/// For small windows: one row of cells with a signal running along it.
pub fn strip(
    theme: &Theme,
    color: Style,
    seconds: Option<f32>,
    width: usize,
) -> Vec<(String, Style)> {
    let count = (width / 4).clamp(1, 9);
    let lit = seconds.map(|s| (s * 3.0) as usize % (count + 2));
    let mut row = Vec::new();
    for i in 0..count {
        if i > 0 {
            let hot = lit == Some(i);
            row.push(("───".to_string(), if hot { color } else { theme.line() }));
        }
        row.push(if lit == Some(i) {
            ("●".into(), theme.text().add_modifier(Modifier::BOLD))
        } else {
            ("○".into(), theme.line())
        });
    }
    row
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::Colors;

    fn draw(seconds: Option<f32>) -> Vec<String> {
        let theme = Theme::new(Colors::Full);
        let rows = picture(&theme, theme.good(), seconds);
        let text = |r: Vec<(String, Style)>| r.into_iter().map(|(s, _)| s).collect();
        rows.into_iter().map(text).collect()
    }

    #[test]
    fn cells_light_up_and_go_dark_again() {
        assert!(!draw(None).concat().contains('●'), "all asleep when still");
        let frames: Vec<String> = (0..8)
            .map(|i| draw(Some(i as f32 * 0.3)).concat())
            .collect();
        assert!(frames.iter().all(|f| f.contains('●') && f.contains('○')));
        assert!(frames.windows(2).all(|w| w[0] != w[1]), "it keeps moving");
    }

    #[test]
    fn every_row_is_the_same_width() {
        assert!(draw(Some(1.0)).iter().all(|r| r.chars().count() == WIDTH));
    }
}
