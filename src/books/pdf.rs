//! Reads PDFs, in a process of their own.
//!
//! PDFs come in every state of repair, and the reader can crash on a strange one or print to
//! the screen. In a separate process, neither can touch the app.

use std::io::{Read, Write};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use pdf_extract::{Document, PlainTextOutput, output_doc_page};
use serde::{Deserialize, Serialize};

use super::file::{FileProblem, Inside};
use crate::claude::Cancel;

/// Starts the program as a PDF reader: this, then the file's path.
pub const HELPER_FLAG: &str = "--read-pdf";
/// Comes just before the answer, after anything the reader itself printed.
const MARK: &str = "\n@@datajack-pdf@@";
const TIME_LIMIT: Duration = Duration::from_secs(180);

#[derive(Serialize, Deserialize, Debug, PartialEq)]
enum Answer {
    Text {
        title: Option<String>,
        author: Option<String>,
        text: String,
    },
    Locked,
    Damaged,
    Pictures,
    Empty,
}

/// What the separate process does. Prints its answer and ends.
pub fn helper(path: &Path) {
    std::panic::set_hook(Box::new(|_| {}));
    // Deeply nested files need more room than the usual stack.
    let path = path.to_path_buf();
    let answer = std::thread::Builder::new()
        .stack_size(64 * 1024 * 1024)
        .spawn(move || extract(&path))
        .ok()
        .and_then(|t| t.join().ok())
        .unwrap_or(Answer::Damaged);
    let answer = serde_json::to_string(&answer).unwrap_or_default();
    let mut out = std::io::stdout().lock();
    let _ = out.write_all(format!("{MARK}{answer}").as_bytes());
    let _ = out.flush();
}

fn extract(path: &Path) -> Answer {
    let Ok(mut doc) = Document::load(path) else {
        return Answer::Damaged;
    };
    // Many PDFs are encrypted with an empty password, which opens for anyone.
    if doc.is_encrypted() && doc.decrypt("").is_err() {
        return Answer::Locked;
    }
    let pages = doc.get_pages();
    let mut text = String::new();
    let mut failed = 0;
    for number in pages.keys() {
        let page = catch_unwind(AssertUnwindSafe(|| {
            let mut page = String::new();
            let mut output = PlainTextOutput::new(&mut page);
            output_doc_page(&doc, &mut output, *number).ok()?;
            Some(page)
        }));
        match page {
            Ok(Some(page)) => {
                text.push_str(page.trim());
                text.push_str("\n\n");
            }
            _ => failed += 1,
        }
    }
    if pages.is_empty() || failed * 2 > pages.len() {
        return Answer::Damaged;
    }
    // Scans often carry a stamp or page numbers, so a few letters do not count as text.
    let letters = text.chars().filter(|c| c.is_alphanumeric()).count();
    if letters < pages.len() * 25 && has_pictures(&doc) {
        return Answer::Pictures;
    }
    if letters == 0 {
        return Answer::Empty;
    }
    let about = |key: &[u8]| {
        let info = doc.trailer.get(b"Info").ok()?;
        let info = doc.dereference(info).ok()?.1.as_dict().ok()?;
        let value = doc
            .dereference(info.get(key).ok()?)
            .ok()?
            .1
            .as_str()
            .ok()?
            .to_vec();
        Some(match value.strip_prefix(b"\xFE\xFF") {
            Some(wide) => encoding_rs::UTF_16BE.decode(wide).0.into_owned(),
            None => encoding_rs::WINDOWS_1252.decode(&value).0.into_owned(),
        })
    };
    Answer::Text {
        title: about(b"Title"),
        author: about(b"Author"),
        text,
    }
}

fn has_pictures(doc: &Document) -> bool {
    doc.objects.values().any(|o| {
        o.as_stream()
            .ok()
            .and_then(|s| s.dict.get(b"Subtype").ok())
            .and_then(|t| t.as_name().ok())
            .is_some_and(|n| n == b"Image")
    })
}

/// Has the separate process read a PDF.
pub fn read(
    program: &Path,
    path: &Path,
    bytes: &[u8],
    cancel: &Cancel,
) -> Result<Inside, FileProblem> {
    // The mark may come a little way in, but a file without one is something else.
    if !bytes[..bytes.len().min(1024)]
        .windows(5)
        .any(|w| w == b"%PDF-")
    {
        return Err(FileProblem::Damaged);
    }
    let mut command = Command::new(program);
    command
        .arg(HELPER_FLAG)
        .arg(path)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x0800_0000); // No window of its own.
    }
    let mut child = command.spawn().map_err(|_| FileProblem::NotAllowed)?;
    let mut stdout = child.stdout.take().expect("stdout is piped");
    let reader = std::thread::spawn(move || {
        let mut said = Vec::new();
        let _ = stdout.read_to_end(&mut said);
        said
    });
    let start = Instant::now();
    while let Ok(None) = child.try_wait() {
        if cancel.is_cancelled() || start.elapsed() > TIME_LIMIT {
            let _ = child.kill();
            let _ = child.wait();
            return Err(if cancel.is_cancelled() {
                FileProblem::Stopped
            } else {
                FileProblem::Damaged
            });
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    let said = String::from_utf8_lossy(&reader.join().unwrap_or_default()).into_owned();
    // No answer means the reader crashed.
    let answer = said
        .rsplit_once(MARK)
        .and_then(|(_, a)| serde_json::from_str(a).ok());
    match answer.unwrap_or(Answer::Damaged) {
        Answer::Text {
            title,
            author,
            text,
        } => Ok(Inside {
            title,
            author,
            text,
        }),
        Answer::Locked => Err(FileProblem::Locked),
        Answer::Damaged => Err(FileProblem::Damaged),
        Answer::Pictures => Err(FileProblem::Pictures),
        Answer::Empty => Err(FileProblem::Empty),
    }
}
