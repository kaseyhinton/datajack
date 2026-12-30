//! Puts the current screen on the terminal.

use std::ops::Range;

use ratatui::Frame;
use ratatui::layout::Rect;
use ratatui::style::Style;
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Paragraph};

use super::app::{Act, App, Goal, MENU, Screen};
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
    let (menu, tabs) = header(app, width as usize);
    frame.render_widget(Paragraph::new(menu), row(0));
    let on_window = |(x, screen): (Range<u16>, Screen)| (left + x.start..left + x.end, screen);
    app.view.tabs = tabs.into_iter().map(on_window).collect();
    frame.render_widget(
        Paragraph::new(footer(app, width as usize)),
        row(area.height - 1),
    );
    if rules == 1 {
        // Quiet lines, each with one end in the colour of the level in use. Nothing moves on
        // them, because movement at the edge of the eye pulls it off the text.
        let color = app.theme.level(app.level_in_use());
        let lit = area.width / 5;
        for (y, mark) in [(1, "▔"), (area.height - 2, "▁")] {
            for i in 0..area.width {
                let far = if y == 1 { i } else { area.width - 1 - i };
                let style = if far < lit { color } else { app.theme.line() };
                frame.buffer_mut()[(area.x + i, area.y + y)]
                    .set_symbol(mark)
                    .set_style(style);
            }
        }
    }

    let body = Rect::new(left, area.y + top, width, area.height - top - bottom);
    app.view.height = body.height as usize;
    let doc = views::build(app, width as usize);
    app.view.lines = doc.lines.len();
    app.view.body = body;
    place(app, &doc);

    let lines: Vec<Line> = doc.lines[app.scroll.min(doc.lines.len())..]
        .iter()
        .take(body.height as usize)
        .map(|l| Line::from_iter(l.spans.iter().map(|(t, s)| Span::styled(t.as_str(), *s))))
        .collect();
    frame.render_widget(Paragraph::new(lines), body);
    if let Some(selection) = &app.selection {
        let style = app.theme.selection();
        let shown = doc.lines.iter().enumerate().skip(app.scroll);
        for (y, (i, line)) in (body.top()..body.bottom()).zip(shown) {
            for x in selection.on(i, &line.words) {
                let x = body.x + x as u16;
                if x < body.right() {
                    frame.buffer_mut()[(x, y)].set_style(style);
                }
            }
        }
    }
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
    app.view.page = doc.lines;
    app.view.spots = doc.spots;
}

/// A thin circuit line down each side of the page, in windows wide enough to have margins. It
/// lies still, and most of the margin stays empty.
fn margins(frame: &mut Frame, app: &App, left: u16, width: u16) {
    let area = frame.area();
    // Two columns beside the page stay empty, and one more for the scroll bar.
    let room = left.saturating_sub(area.x + 2);
    let (top, bottom) = (area.y + 2, area.bottom().saturating_sub(2));
    let height = bottom.saturating_sub(top);
    if app.theme.colors == Colors::None || room < 6 || height < 12 {
        return;
    }
    let (wire, node) = (app.theme.faint(), app.theme.line());
    let buffer = frame.buffer_mut();
    let right = area.right() - 1;
    // Marks on the left, and their mirror images on the right.
    let mut put = |across: u16, y: u16, marks: [&'static str; 2], style: Style| {
        for (x, mark) in [(area.x + across, marks[0]), (right - across, marks[1])] {
            if x < left - 2 || x > left + width + 2 {
                buffer[(x, y)].set_symbol(mark).set_style(style);
            }
        }
    };
    const OUTER: u16 = 1;
    let inner = OUTER + (room - 2).min(8);
    // One line comes down from the top, steps in towards the page and ends. The other comes up
    // from the bottom and does the same.
    let (high, low) = (top + height * 2 / 5, top + height * 7 / 10);
    for y in (top..high).chain(low + 1..bottom) {
        put(OUTER, y, ["│", "│"], wire);
    }
    put(OUTER, high, ["└", "┘"], wire);
    put(OUTER, low, ["┌", "┐"], wire);
    for x in OUTER + 1..inner {
        put(x, high, ["─", "─"], wire);
        put(x, low, ["─", "─"], wire);
    }
    put(inner, high, ["○", "○"], node);
    put(inner, low, ["○", "○"], node);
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
        Goal::Latest => app.scroll = doc.latest.unwrap_or(doc.anchor),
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
            // A box taller than the window follows the cursor.
            if let Some(caret) = doc.caret {
                let lowest = (caret + 1).saturating_sub(height);
                app.scroll = app.scroll.clamp(lowest, caret.max(lowest));
            }
        }
    }
    app.scroll = app.scroll.min(last);
}

/// The menu, and the columns each of its names is in, counted from the start of the line.
fn header(app: &App, width: usize) -> (Line<'static>, Vec<(Range<u16>, Screen)>) {
    const GAP: usize = 2;
    let name = Span::styled("▓▒░ DATAJACK", app.theme.heading());
    if app.screen == Screen::Setup {
        return (Line::from(name), Vec::new());
    }
    let here = app.tab();
    let tab = |label: &str, screen: Screen| {
        // Marks show which one is open too, for terminals with few colours.
        if screen != here {
            Span::styled(format!(" {label} "), app.theme.text())
        } else if app.focus == Act::Menu {
            Span::styled(format!("►{label} "), app.theme.focus())
        } else {
            Span::styled(format!("[{label}]"), app.theme.heading())
        }
    };
    let tabs: Vec<(Span, Screen)> = MENU.iter().map(|(l, s)| (tab(l, *s), *s)).collect();
    let size = tabs.iter().map(|(t, _)| t.width() + GAP).sum::<usize>() - GAP;

    let mut spans = Vec::new();
    let mut at = 0;
    if name.width() + GAP + size <= width {
        at = name.width() + GAP;
        spans.extend([name, Span::raw(" ".repeat(GAP))]);
    }
    // With no room for every name, only the open one is shown.
    let fits = size <= width;
    let mut places = Vec::new();
    for (span, screen) in tabs {
        if !fits && screen != here {
            continue;
        }
        let end = at + span.width();
        places.push((at as u16..end as u16, screen));
        at = end + GAP;
        spans.extend([span, Span::raw(" ".repeat(GAP))]);
    }
    if !fits {
        spans.push(Span::styled("Esc for more", app.theme.dim()));
    }
    (Line::from(spans), places)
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
