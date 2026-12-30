//! The colours and what each one means.

use ratatui::style::{Color, Modifier, Style};

use crate::teach::Level;

/// How many colours the terminal can show.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Colors {
    /// Millions.
    Full,
    /// 256.
    Indexed,
    /// The terminal's own 16, on its own background, so the app matches it.
    Basic,
    /// None: only bold, underline and reversed text.
    None,
}

impl Colors {
    /// The terminal's own colours, unless the environment asks for others in
    /// `DATAJACK_COLORS`.
    pub fn detect() -> Self {
        Self::from_env(|name| std::env::var(name).ok().filter(|v| !v.is_empty()))
    }

    fn from_env(var: impl Fn(&str) -> Option<String>) -> Self {
        match var("DATAJACK_COLORS").as_deref() {
            Some("full") => return Colors::Full,
            Some("256") => return Colors::Indexed,
            Some("none") => return Colors::None,
            Some("16" | "terminal") => return Colors::Basic,
            _ => {}
        }
        if var("NO_COLOR").is_some() {
            return Colors::None;
        }
        Colors::Basic
    }
}

/// One colour of the palette: its exact shade, and the nearest of the basic 16.
#[derive(Clone, Copy)]
struct Shade(u8, u8, u8, Color);

const BACKGROUND: Shade = Shade(0x0A, 0x0E, 0x16, Color::Reset);
const TEXT: Shade = Shade(0xDC, 0xE6, 0xEE, Color::Reset);
const DIM: Shade = Shade(0x8A, 0x9B, 0xAD, Color::Gray);
const LINE: Shade = Shade(0x56, 0x6A, 0x84, Color::DarkGray);
/// Behind cards and the bars at the top and bottom.
const PANEL: Shade = Shade(0x10, 0x18, 0x26, Color::Reset);
/// Behind things to press.
const CHIP: Shade = Shade(0x1D, 0x22, 0x3C, Color::Reset);
/// The circuit lines in the margins. Decoration only.
const FAINT: Shade = Shade(0x26, 0x33, 0x47, Color::DarkGray);
const CYAN: Shade = Shade(0x22, 0xE6, 0xFF, Color::LightCyan);
const VIOLET: Shade = Shade(0xB7, 0x94, 0xFF, Color::LightMagenta);
const GREEN: Shade = Shade(0x4B, 0xF5, 0x9B, Color::LightGreen);
const AMBER: Shade = Shade(0xFF, 0xC2, 0x4B, Color::LightYellow);
const BLUE: Shade = Shade(0x6C, 0xA8, 0xFF, Color::LightBlue);
const PINK: Shade = Shade(0xFF, 0x7A, 0xD9, Color::Magenta);
const RED: Shade = Shade(0xFF, 0x7A, 0x85, Color::LightRed);

#[derive(Debug, Clone, Copy)]
pub struct Theme {
    pub colors: Colors,
}

impl Theme {
    pub fn new(colors: Colors) -> Self {
        Theme { colors }
    }

    fn color(&self, Shade(r, g, b, basic): Shade) -> Color {
        match self.colors {
            Colors::Full => Color::Rgb(r, g, b),
            Colors::Indexed => Color::Indexed(nearest_256(r, g, b)),
            Colors::Basic => basic,
            Colors::None => Color::Reset,
        }
    }

    fn fg(&self, shade: Shade) -> Style {
        Style::new().fg(self.color(shade))
    }

    /// The page itself.
    pub fn page(&self) -> Style {
        self.fg(TEXT).bg(self.color(BACKGROUND))
    }

    /// Text to read.
    pub fn text(&self) -> Style {
        self.fg(TEXT)
    }

    /// Labels, hints and other quiet text.
    pub fn dim(&self) -> Style {
        self.quiet(DIM)
    }

    pub fn line(&self) -> Style {
        self.quiet(LINE)
    }

    /// A colour that stands back. Some terminal themes hide their own dark grey, so there the
    /// usual text colour is dimmed instead.
    fn quiet(&self, shade: Shade) -> Style {
        match self.colors {
            Colors::Basic => Style::new().add_modifier(Modifier::DIM),
            _ => self.fg(shade),
        }
    }

    /// Text marked with the mouse.
    pub fn selection(&self) -> Style {
        self.page()
            .add_modifier(Modifier::REVERSED)
            .remove_modifier(Modifier::DIM)
    }

    pub fn heading(&self) -> Style {
        self.fg(CYAN).add_modifier(Modifier::BOLD)
    }

    /// Things the learner can press.
    pub fn action(&self) -> Style {
        self.fg(VIOLET)
    }

    /// A button that is not focused.
    pub fn chip(&self) -> Style {
        self.fg(VIOLET).bg(self.color(CHIP))
    }

    /// The words on such a button.
    pub fn chip_text(&self) -> Style {
        self.fg(TEXT).bg(self.color(CHIP))
    }

    /// Laid under cards and bars.
    pub fn panel(&self) -> Style {
        Style::new().bg(self.color(PANEL))
    }

    pub fn faint(&self) -> Style {
        self.fg(FAINT)
    }

    /// The one thing Enter will press.
    pub fn focus(&self) -> Style {
        match self.colors {
            Colors::Full | Colors::Indexed => Style::new()
                .fg(self.color(BACKGROUND))
                .bg(self.color(CYAN))
                .add_modifier(Modifier::BOLD),
            _ => Style::new().add_modifier(Modifier::REVERSED | Modifier::BOLD),
        }
    }

    /// Each level's own colour, from a green surface down to a pink deep.
    pub fn level(&self, level: Level) -> Style {
        self.fg(match level {
            Level::Elementary => GREEN,
            Level::Moderate => CYAN,
            Level::Advanced => BLUE,
            Level::Professional => VIOLET,
            Level::Elite => PINK,
        })
    }

    pub fn good(&self) -> Style {
        self.fg(GREEN)
    }

    pub fn warn(&self) -> Style {
        self.fg(AMBER)
    }

    pub fn bad(&self) -> Style {
        self.fg(RED)
    }
}

/// The closest colour in the 6 by 6 by 6 cube or the grey ramp of a 256-colour terminal.
fn nearest_256(r: u8, g: u8, b: u8) -> u8 {
    const STEPS: [i32; 6] = [0, 95, 135, 175, 215, 255];
    let far =
        |a: [i32; 3], b: [i32; 3]| -> i32 { a.iter().zip(b).map(|(x, y)| (x - y) * (x - y)).sum() };
    let want = [r as i32, g as i32, b as i32];
    let near = want.map(|v| (0..6).min_by_key(|&i| (STEPS[i] - v).abs()).unwrap());
    let cube = near.map(|i| STEPS[i]);
    let gray = ((want.iter().sum::<i32>() / 3 - 8).max(0) / 10).min(23);
    let gray_value = [8 + gray * 10; 3];
    if far(gray_value, want) < far(cube, want) {
        232 + gray as u8
    } else {
        (16 + 36 * near[0] + 6 * near[1] + near[2]) as u8
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn with(vars: &'static [(&str, &str)]) -> Colors {
        Colors::from_env(|n| {
            vars.iter()
                .find(|(k, _)| *k == n)
                .map(|(_, v)| v.to_string())
        })
    }

    #[test]
    fn matches_the_terminal_unless_told_otherwise() {
        assert_eq!(with(&[]), Colors::Basic);
        assert_eq!(with(&[("COLORTERM", "truecolor")]), Colors::Basic);
        assert_eq!(with(&[("DATAJACK_COLORS", "full")]), Colors::Full);
        assert_eq!(with(&[("DATAJACK_COLORS", "256")]), Colors::Indexed);
        assert_eq!(
            with(&[("COLORTERM", "truecolor"), ("NO_COLOR", "1")]),
            Colors::None
        );
        assert_eq!(
            with(&[("NO_COLOR", "1"), ("DATAJACK_COLORS", "16")]),
            Colors::Basic
        );
    }

    /// How far apart two shades are, by the web's accessibility measure.
    fn contrast(a: Shade, b: Shade) -> f64 {
        let light = |Shade(r, g, b, _): Shade| {
            let [r, g, b] = [r, g, b].map(|v| {
                let v = v as f64 / 255.0;
                if v <= 0.04045 {
                    v / 12.92
                } else {
                    ((v + 0.055) / 1.055).powf(2.4)
                }
            });
            0.2126 * r + 0.7152 * g + 0.0722 * b + 0.05
        };
        let (a, b) = (light(a), light(b));
        a.max(b) / a.min(b)
    }

    #[test]
    fn everything_stands_out_from_what_is_behind_it() {
        for back in [BACKGROUND, PANEL, CHIP] {
            assert!(contrast(TEXT, back) >= 12.0);
            for shade in [DIM, CYAN, VIOLET, GREEN, AMBER, BLUE, PINK, RED] {
                assert!(contrast(shade, back) >= 5.0);
            }
            assert!(contrast(LINE, back) >= 2.8, "edges of boxes can be seen");
        }
    }

    #[test]
    fn every_level_has_its_own_colour() {
        for colors in [Colors::Full, Colors::Indexed, Colors::Basic] {
            let theme = Theme::new(colors);
            let mut seen: Vec<Style> = Level::ALL.map(|l| theme.level(l)).to_vec();
            seen.dedup();
            assert_eq!(seen.len(), 5, "{colors:?}");
        }
    }

    #[test]
    fn finds_the_nearest_of_256() {
        assert_eq!(nearest_256(0, 0, 0), 16);
        assert_eq!(nearest_256(255, 0, 0), 196);
        assert_eq!(nearest_256(0x0A, 0x0E, 0x16), 232);
    }
}
