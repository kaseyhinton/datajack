//! Runs the app in a real terminal.

use std::io;
use std::time::{Duration, Instant};

use ratatui::crossterm::event::{self, DisableBracketedPaste, EnableBracketedPaste};
use ratatui::crossterm::execute;
use ratatui::crossterm::terminal::{BeginSynchronizedUpdate, EndSynchronizedUpdate};

use super::{App, draw};

pub fn run(mut app: App) -> io::Result<()> {
    let mut terminal = ratatui::try_init()?;
    let _ = execute!(io::stdout(), EnableBracketedPaste);
    let outcome = main_loop(&mut terminal, &mut app);
    let _ = execute!(io::stdout(), DisableBracketedPaste);
    ratatui::restore();
    app.shut_down();
    outcome
}

/// How often to look for news from background work when nothing is moving.
const IDLE: Duration = Duration::from_millis(50);

fn main_loop(terminal: &mut ratatui::DefaultTerminal, app: &mut App) -> io::Result<()> {
    let mut stale = true;
    let mut drawn = Instant::now();
    while !app.quit {
        stale |= app.catch_up();
        stale |= app.settle();
        let due = app.next_frame().is_some_and(|gap| drawn.elapsed() >= gap);
        if stale || due {
            // The terminal shows the frame in one go, so movement never tears.
            execute!(io::stdout(), BeginSynchronizedUpdate)?;
            terminal.draw(|frame| draw(frame, app))?;
            execute!(io::stdout(), EndSynchronizedUpdate)?;
            drawn = Instant::now();
            stale = false;
        }
        let wait = app
            .next_frame()
            .map_or(IDLE, |gap| gap.saturating_sub(drawn.elapsed()).min(IDLE));
        // Every key that is waiting is handled before the next drawing, so typing never lags.
        if event::poll(wait)? {
            loop {
                app.event(event::read()?);
                stale = true;
                if app.quit || !event::poll(Duration::ZERO)? {
                    break;
                }
            }
        }
    }
    Ok(())
}
