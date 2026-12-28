//! Opens a page in the learner's web browser.

use std::io;
use std::process::{Command, Stdio};

/// `DATAJACK_BROWSER` names a program to use instead of the usual browser.
pub fn open(url: &str) -> io::Result<()> {
    if !is_web_address(url) {
        return Err(io::Error::other("not a web address"));
    }
    let chosen = std::env::var_os("DATAJACK_BROWSER").filter(|b| !b.is_empty());
    let mut command = match chosen {
        Some(program) => Command::new(program),
        None if cfg!(windows) => {
            // Hands the address straight to Windows, with no command line to misread it.
            let mut c = Command::new("rundll32");
            c.arg("url.dll,FileProtocolHandler");
            c
        }
        None if cfg!(target_os = "macos") => Command::new("open"),
        None => Command::new("xdg-open"),
    };
    let mut child = command
        .arg(url)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()?;
    std::thread::spawn(move || child.wait());
    Ok(())
}

/// Addresses come from the web, so nothing but a plain web page is ever opened.
fn is_web_address(url: &str) -> bool {
    let lower = url.to_ascii_lowercase();
    (lower.starts_with("https://") || lower.starts_with("http://"))
        && !url.contains(|c: char| c.is_whitespace() || c.is_control() || c == '"')
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_web_pages_are_opened() {
        assert!(is_web_address(
            "https://en.wikipedia.org/wiki/Jazz_(music)?a=1&b=2"
        ));
        for bad in [
            "file:///C:/x.exe",
            "C:\\x.exe",
            "javascript:alert(1)",
            "https://a b",
            "",
            "\"https://a\"",
        ] {
            assert!(!is_web_address(bad), "{bad}");
        }
    }
}
