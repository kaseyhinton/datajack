//! Puts the current screen on the terminal.

use ratatui::Frame;
use ratatui::layout::Rect;
use ratatui::style::Style;
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Paragraph};

use super::app::{App, Goal, MENU, MOTION_KEY, Screen};
use super::doc::clip;
use super::motion::{self, Motion, Stage};
use super::opening;
use super::theme::Colors;
use super::views;

/// Lines longer than this are tiring to read.
const MAX_WIDTH: u16 = 92;

pub fn draw(frame: &mut Frame, app: &mut App) {
    let area = frame.area();
    if let Some(opening) = &app.opening {
        opening::draw(frame, app, opening);
        return;
    }
    frame.render_widget(Block::new().style(app.theme.page()), area);
    if area.width < 24 || area.height < 6 {
        let note = Paragraph::new("Please make this window bigger.").style(app.theme.warn());
        frame.render_widget(note, area);
        return;
    }

    // Small windows give the rule lines up to make room for text.
    let rules = u16::from(area.height >= 14);
    let top = 1 + rules;
    let bottom = 1 + rules;
    // One column each side, and one more for the scroll bar.
    let width = (area.width - 3).min(MAX_WIDTH);
    let left = area.x + (area.width - width) / 2;
    let row = |y: u16| Rect::new(left, area.y + y, width, 1);

    margins(frame, app, left, width);
    let bar = |y: u16| Rect::new(area.x, area.y + y, area.width, 1);
    frame.render_widget(Block::new().style(app.theme.panel()), bar(0));
    frame.render_widget(Block::new().style(app.theme.panel()), bar(area.height - 1));
    frame.render_widget(Paragraph::new(header(app, width as usize)), row(0));
    frame.render_widget(
        Paragraph::new(footer(app, width as usize)),
        row(area.height - 1),
    );
    if rules == 1 {
        // The frame takes the colour of the level in use, so going deeper changes the whole room.
        let color = app.theme.level(app.level_in_use());
        for (y, mark) in [(1, "▔"), (area.height - 2, "▁")] {
            let rule = mark.repeat(area.width as usize);
            frame.render_widget(Paragraph::new(rule).style(color), bar(y));
            if app.settings.motion == Motion::Full {
                // A spark runs along the line, one way on top and the other way below.
                let run = (app.born.elapsed().as_millis() / 24) as u16 % (area.width * 3);
                for i in (0..6)
                    .filter_map(|i| run.checked_sub(i))
                    .filter(|i| *i < area.width)
                {
                    let x = if y == 1 {
                        area.x + i
                    } else {
                        area.right() - 1 - i
                    };
                    frame.buffer_mut()[(x, area.y + y)].set_style(app.theme.text());
                }
            }
        }
    }

    let body = Rect::new(left, area.y + top, width, area.height - top - bottom);
    let doc = views::build(app, width as usize);
    app.view.height = body.height as usize;
    app.view.lines = doc.lines.len();
    place(app, &doc);

    let lines: Vec<Line> = doc.lines[app.scroll.min(doc.lines.len())..]
        .iter()
        .take(body.height as usize)
        .map(|l| Line::from_iter(l.spans.iter().map(|(t, s)| Span::styled(t.as_str(), *s))))
        .collect();
    frame.render_widget(Paragraph::new(lines), body);
    scroll_bar(frame, app, body);
    if app.settings.motion == Motion::Full {
        let row = |line: usize| line.saturating_sub(app.scroll).min(body.height as usize) as u16;
        let (from, to) = (row(doc.fresh.start), row(doc.fresh.end));
        let level = app.level_in_use();
        // What the next effect starts from is the finished screen, never one part way.
        let finished = frame.buffer_mut().clone();
        if let Some(effect) = &app.effect
            && let Some(t) = effect.at()
        {
            let mut stage = Stage {
                buffer: frame.buffer_mut(),
                body,
                fresh: Rect::new(body.x, body.y + from, body.width, to - from),
                theme: app.theme,
                level: app.theme.level(level),
                level_name: format!("LEVEL {}: {}", level.number(), level.name()),
            };
            motion::apply(effect.kind, t, effect.before.as_ref(), &mut stage);
        }
        app.drawn = Some(finished);
    }
}

/// Sleeping brain cells beside the page, in windows wide enough to have margins.
fn margins(frame: &mut Frame, app: &App, left: u16, width: u16) {
    let area = frame.area();
    if app.theme.colors == Colors::None {
        return;
    }
    let beat = match app.settings.motion {
        Motion::Full => (app.born.elapsed().as_millis() / 600) as u16,
        _ => 0,
    };
    let buffer = frame.buffer_mut();
    for y in area.top() + 2..area.bottom().saturating_sub(2) {
        // Two columns beside the page stay empty, and one more for the scroll bar.
        let sides = (area.left()..left.saturating_sub(2)).chain(left + width + 3..area.right());
        for x in sides {
            if let Some(mark) = cell_mark(x, y) {
                // Now and then one cell wakes for a moment.
                let awake = beat > 0
                    && matches!(mark, "●" | "•")
                    && scatter(x.wrapping_add(beat.wrapping_mul(97)), y).is_multiple_of(24);
                let style = if awake {
                    app.theme.action()
                } else {
                    app.theme.faint()
                };
                buffer[(x, y)].set_symbol(mark).set_style(style);
            }
        }
    }
}

/// What lies at a spot in the margins: mostly nothing, always the same.
fn cell_mark(x: u16, y: u16) -> Option<&'static str> {
    match scatter(x, y) % 40 {
        0 => Some("●"),
        1 | 2 => Some("•"),
        3 => Some("╱"),
        4 => Some("╲"),
        5..=8 => Some("·"),
        _ => None,
    }
}

/// A number that looks random but is the same every time for the same spot.
pub(super) fn scatter(x: u16, y: u16) -> u32 {
    let mut n = (x as u32).wrapping_mul(0x9E37_79B1) ^ (y as u32).wrapping_mul(0x85EB_CA77);
    n = (n ^ (n >> 15)).wrapping_mul(0x2C1B_3C6D);
    n = (n ^ (n >> 12)).wrapping_mul(0x297A_2D39);
    n ^ (n >> 15)
}

/// Settles where the page is scrolled to.
fn place(app: &mut App, doc: &super::doc::Doc) {
    let height = app.view.height;
    let last = app.view.lines.saturating_sub(height);
    match std::mem::replace(&mut app.goal, Goal::Stay) {
        Goal::Stay => {}
        Goal::Anchor => {
            app.scroll = if app.view.lines <= height {
                0
            } else {
                doc.anchor
            }
        }
        Goal::Focus => {
            if let Some(spot) = doc.spot(app.focus) {
                // One line of room below keeps the edge of a box in sight.
                let end = (spot.end + 1).min(app.view.lines);
                if end > app.scroll + height {
                    app.scroll = end - height;
                }
                if spot.start < app.scroll {
                    app.scroll = spot.start;
                }
            }
        }
    }
    app.scroll = app.scroll.min(last);
}

/// The menu on the left, and the level on the right, where scrolling cannot hide it.
fn header(app: &App, width: usize) -> Line<'static> {
    let level = app.level_in_use();
    let right = Span::styled(format!("Level {}", level.number()), app.theme.level(level));
    let name = Span::styled("▓▒░ DATAJACK", app.theme.heading());
    if app.screen == Screen::Setup {
        return Line::from(name);
    }

    let menu = |short: bool| -> Vec<Span<'static>> {
        let mut spans = Vec::new();
        for (key, long_name, short_name, screen) in MENU {
            let open = screen == app.screen.home();
            let label = if short { short_name } else { long_name };
            let style = if open {
                app.theme.heading()
            } else {
                app.theme.dim()
            };
            spans.push(Span::raw(if short { " " } else { "  " }));
            spans.push(Span::styled(format!("F{key} "), app.theme.action()));
            // The open screen is marked with brackets too, for terminals with few colours.
            let label = if open {
                format!("[{label}]")
            } else {
                format!(" {label} ")
            };
            spans.push(Span::styled(label, style));
        }
        let motion = app.settings.motion.name();
        spans.push(Span::raw(if short { " " } else { "  " }));
        spans.push(Span::styled(format!("F{MOTION_KEY} "), app.theme.action()));
        let label = if short { "Anim" } else { "Animation" };
        spans.push(Span::styled(format!(" {label}: {motion}"), app.theme.dim()));
        spans
    };
    let size = |spans: &[Span]| spans.iter().map(Span::width).sum::<usize>();
    // With no room for every name, only the open screen's is shown.
    let open = MENU.iter().find(|m| m.3 == app.screen.home());
    let tiny = vec![
        Span::styled(format!("F1-F{MOTION_KEY} "), app.theme.action()),
        Span::styled(
            open.map_or(String::new(), |m| format!("[{}]", m.2)),
            app.theme.heading(),
        ),
    ];
    let choices = [
        [vec![name], menu(false)].concat(),
        menu(false),
        menu(true),
        tiny,
    ];
    let room = width.saturating_sub(right.width() + 1);
    let fits = choices.iter().position(|c| size(c) <= room).unwrap_or(3);
    let mut spans = choices[fits].clone();
    let gap = width.saturating_sub(size(&spans) + right.width());
    spans.push(Span::raw(" ".repeat(gap)));
    spans.push(right);
    Line::from(spans)
}

/// The keys that work here, or a notice if there is one.
fn footer(app: &App, width: usize) -> Line<'static> {
    if let Some(notice) = &app.notice {
        return Line::styled(clip(notice, width), app.theme.warn());
    }
    let mut spans = Vec::new();
    let mut used = 0;
    for (key, does) in views::hints(app) {
        let size = key.chars().count() + does.chars().count() + 3;
        if used + size > width + 2 {
            continue;
        }
        used += size;
        spans.push(Span::styled(key, app.theme.action()));
        spans.push(Span::styled(format!(" {does}  "), app.theme.dim()));
    }
    Line::from(spans)
}

/// A bar beside the page that shows there is more to see.
fn scroll_bar(frame: &mut Frame, app: &App, body: Rect) {
    let (height, lines) = (app.view.height, app.view.lines);
    if lines <= height {
        return;
    }
    let size = (height * height / lines).max(1);
    let start = app.scroll * (height - size) / (lines - height);
    for y in 0..height {
        let on = (start..start + size).contains(&y);
        let (mark, style): (&str, Style) = if on {
            ("█", app.theme.action())
        } else {
            ("│", app.theme.line())
        };
        let cell = Rect::new(body.right() + 1, body.y + y as u16, 1, 1);
        frame.render_widget(Paragraph::new(mark).style(style), cell);
    }
}
