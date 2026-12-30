//! Puts text on the computer's clipboard.

use std::io::{self, Write};
use std::sync::Mutex;

use ratatui::crossterm::{clipboard::CopyToClipboard, execute};

/// Kept open, because on Linux the text is gone as soon as its owner lets go.
static BOARD: Mutex<Option<arboard::Clipboard>> = Mutex::new(None);

pub fn copy(text: &str) -> io::Result<()> {
    if copy_here(text).is_ok() {
        return Ok(());
    }
    // Over a remote connection there is no clipboard here, but the terminal may pass it on.
    let mut out = io::stdout();
    execute!(out, CopyToClipboard::to_clipboard_from(text))?;
    out.flush()
}

fn copy_here(text: &str) -> Result<(), arboard::Error> {
    let mut board = BOARD.lock().unwrap_or_else(|e| e.into_inner());
    if board.is_none() {
        *board = Some(arboard::Clipboard::new()?);
    }
    match board.as_mut() {
        Some(board) => board.set_text(text),
        None => Err(arboard::Error::ClipboardNotSupported),
    }
}
