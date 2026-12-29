//! Puts the current screen on the terminal.

use ratatui::Frame;
use ratatui::layout::Rect;
use ratatui::style::Style;
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Paragraph};

use super::app::{App, Goal, MENU, Screen};
use super::doc::clip;
use super::views;

/// Lines longer than this are tiring to read.
const MAX_WIDTH: u16 = 92;

pub fn draw(frame: &mut Frame, app: &mut App) {
    let area = frame.area();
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

    frame.render_widget(Paragraph::new(header(app, width as usize)), row(0));
    frame.render_widget(
        Paragraph::new(footer(app, width as usize)),
        row(area.height - 1),
    );
    if rules == 1 {
        let rule = "─".repeat(width as usize);
        frame.render_widget(Paragraph::new(rule.clone()).style(app.theme.line()), row(1));
        frame.render_widget(
            Paragraph::new(rule).style(app.theme.line()),
            row(area.height - 2),
        );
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
    let name = Span::styled("DATAJACK", app.theme.heading());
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
        spans
    };
    let size = |spans: &[Span]| spans.iter().map(Span::width).sum::<usize>();
    let choices = [[vec![name], menu(false)].concat(), menu(false), menu(true)];
    let room = width.saturating_sub(right.width() + 1);
    let fits = choices.iter().position(|c| size(c) <= room).unwrap_or(2);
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
