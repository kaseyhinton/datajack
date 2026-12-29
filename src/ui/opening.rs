//! The opening: a cable plugs in, and scattered signs come together to form the name.

use std::time::{Duration, Instant};

use ratatui::Frame;
use ratatui::style::{Modifier, Style};
use ratatui::widgets::Block;

use super::app::App;
use super::draw::scatter;
use super::motion::Motion;
use crate::claude::Status;

/// It is always over by now, whether or not Claude has answered.
const LASTS: Duration = Duration::from_millis(2600);
/// With animation turned down, the finished name is shown for a moment.
const LASTS_STILL: Duration = Duration::from_millis(1200);

const NAME: [&str; 6] = [
    "██████╗  █████╗ ████████╗ █████╗      ██╗ █████╗  ██████╗██╗  ██╗",
    "██╔══██╗██╔══██╗╚══██╔══╝██╔══██╗     ██║██╔══██╗██╔════╝██║ ██╔╝",
    "██║  ██║███████║   ██║   ███████║     ██║███████║██║     █████╔╝ ",
    "██║  ██║██╔══██║   ██║   ██╔══██║██   ██║██╔══██║██║     ██╔═██╗ ",
    "██████╔╝██║  ██║   ██║   ██║  ██║╚█████╔╝██║  ██║╚██████╗██║  ██╗",
    "╚═════╝ ╚═╝  ╚═╝   ╚═╝   ╚═╝  ╚═╝ ╚════╝ ╚═╝  ╚═╝ ╚═════╝╚═╝  ╚═╝",
];
const SMALL_NAME: [&str; 1] = ["D A T A J A C K"];
const NOISE: [&str; 8] = ["0", "1", "/", "\\", "#", "+", "░", "▒"];

pub struct Opening {
    started: Instant,
    still: bool,
}

impl Opening {
    /// None when the learner turned animation off.
    pub fn new(motion: Motion) -> Option<Self> {
        (motion != Motion::Off).then(|| Opening {
            started: Instant::now(),
            still: motion == Motion::Less,
        })
    }

    pub fn is_over(&self) -> bool {
        self.started.elapsed() >= if self.still { LASTS_STILL } else { LASTS }
    }

    /// How far along it is, from 0 to 1.
    fn at(&self) -> f32 {
        match self.still {
            true => 1.0,
            false => self.started.elapsed().as_secs_f32() / LASTS.as_secs_f32(),
        }
    }
}

pub fn draw(frame: &mut Frame, app: &App, opening: &Opening) {
    draw_at(frame, app, opening.at());
}

/// Part of the whole, from 0 to 1.
fn part(t: f32, from: f32, to: f32) -> f32 {
    ((t - from) / (to - from)).clamp(0.0, 1.0)
}

fn draw_at(frame: &mut Frame, app: &App, t: f32) {
    let area = frame.area();
    let theme = app.theme;
    frame.render_widget(Block::new().style(theme.page()), area);
    let name: &[&str] = if area.width >= 72 && area.height >= 12 {
        &NAME
    } else {
        &SMALL_NAME
    };
    let width = name[0].chars().count() as u16;
    let height = name.len() as u16;
    if area.width < width || area.height < 6 {
        return;
    }
    let left = area.x + (area.width - width) / 2;
    let top = area.y + (area.height - height - 4) / 2;
    let buffer = frame.buffer_mut();

    // The cable runs in from the left, along the row under the name, and clicks into a socket.
    let row = top + height + 1;
    let socket = area.x + area.width / 2;
    let reach = area.x + (part(t, 0.0, 0.2) * (socket - area.x) as f32) as u16;
    let plugged = t >= 0.2;
    for x in area.x..reach {
        // Once it is in, light runs down the cable.
        let light = plugged && (x as f32 / 9.0 - t * 14.0).rem_euclid(3.0) < 1.0;
        let style = if light {
            theme.heading()
        } else {
            theme.action()
        };
        buffer[(x, row)].set_symbol("━").set_style(style);
    }
    let plug = if plugged { "╋" } else { "╸" };
    let spark = theme.good().add_modifier(Modifier::BOLD);
    buffer[(reach, row)].set_symbol(plug).set_style(spark);
    if plugged {
        // The current goes on to the right.
        let beyond = area.right() - socket - 1;
        for i in 0..(part(t, 0.2, 0.35) * beyond as f32) as u16 {
            buffer[(socket + 1 + i, row)]
                .set_symbol("━")
                .set_style(theme.line());
        }
    }

    // Every sign of the name flies in from a place of its own.
    // DATA in one colour, JACK in another.
    let color = |x: u16| match x < width / 2 + 1 {
        true => theme.heading(),
        false => theme.action().add_modifier(Modifier::BOLD),
    };
    for (dy, line) in name.iter().enumerate() {
        for (dx, sign) in line.chars().enumerate() {
            if sign == ' ' {
                continue;
            }
            let (dx, dy) = (dx as u16, dy as u16);
            let luck = scatter(dx, dy + 90);
            let late = (luck % 100) as f32 / 100.0 * 0.18;
            let p = part(t, 0.2 + late, 0.46 + late);
            if p <= 0.0 {
                continue;
            }
            let p = 1.0 - (1.0 - p).powi(3);
            let from = (
                (luck / 100 % area.width as u32) as f32,
                (luck / 7919 % area.height as u32) as f32,
            );
            let to = ((left + dx - area.x) as f32, (top + dy - area.y) as f32);
            let x = area.x + (from.0 + (to.0 - from.0) * p).round() as u16;
            let y = area.y + (from.1 + (to.1 - from.1) * p).round() as u16;
            let cell = &mut buffer[(x, y)];
            if p >= 0.999 {
                cell.set_char(sign).set_style(color(dx));
            } else {
                let pick = (luck as usize + (t * 40.0) as usize) % NOISE.len();
                cell.set_symbol(NOISE[pick]).set_style(theme.good());
            }
        }
    }

    let checking = app.is_checking();
    let dots = ".".repeat(1 + (t * 9.0) as usize % 3);
    let (say, style) = match &app.status {
        _ if checking => (format!("Checking that Claude is ready{dots}"), theme.dim()),
        Status::Ready => ("Claude is ready".to_string(), theme.good()),
        _ => ("Claude needs setting up first".to_string(), theme.warn()),
    };
    let mut center = |y: u16, text: &str, style: Style| {
        let width = text.chars().count() as u16;
        if y < area.bottom() && width <= area.width {
            buffer.set_string(area.x + (area.width - width) / 2, y, text, style);
        }
    };
    center(row + 1, &say, style);
    center(row + 2, "Press any key to start", theme.dim());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_never_lasts_more_than_three_seconds() {
        assert!(LASTS <= Duration::from_secs(3) && LASTS_STILL <= Duration::from_secs(3));
    }

    #[test]
    fn the_name_is_straight() {
        assert!(
            NAME.iter()
                .all(|l| l.chars().count() == NAME[0].chars().count())
        );
    }

    #[test]
    fn nothing_moves_when_animation_is_off() {
        assert!(Opening::new(Motion::Off).is_none());
        assert_eq!(Opening::new(Motion::Less).unwrap().at(), 1.0);
    }
}
