//! Finds the `claude` program.

use std::path::{Path, PathBuf};

#[cfg(windows)]
const NAMES: &[&str] = &["claude.exe", "claude.cmd"];
#[cfg(not(windows))]
const NAMES: &[&str] = &["claude"];

/// Looks on the PATH, then where Claude's own installer and npm put it.
///
/// The second part matters right after an install: a program that is already
/// running does not see the new PATH.
pub fn find_claude() -> Option<PathBuf> {
    if let Some(chosen) = std::env::var_os("DATAJACK_CLAUDE").filter(|p| !p.is_empty()) {
        return Some(PathBuf::from(chosen)).filter(|p| p.is_file());
    }
    let path = std::env::var_os("PATH").unwrap_or_default();
    let mut folders: Vec<PathBuf> = std::env::split_paths(&path).collect();
    if let Some(home) = dirs::home_dir() {
        folders.push(home.join(".local").join("bin"));
        folders.push(home.join(".claude").join("local"));
    }
    if cfg!(windows) {
        folders.extend(dirs::config_dir().map(|d| d.join("npm")));
    } else {
        folders.push("/usr/local/bin".into());
        folders.push("/opt/homebrew/bin".into());
    }
    look_in(&folders)
}

fn look_in(folders: &[impl AsRef<Path>]) -> Option<PathBuf> {
    folders
        .iter()
        .filter(|f| f.as_ref().is_absolute())
        .flat_map(|f| NAMES.iter().map(move |n| f.as_ref().join(n)))
        .find(|p| p.is_file())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_nothing_in_folders_without_claude() {
        assert_eq!(
            look_in(&[std::env::temp_dir().join("datajack-no-such-folder")]),
            None
        );
    }

    #[test]
    fn finds_the_program_in_a_later_folder() {
        let dir = std::env::temp_dir().join(format!("datajack-find-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let program = dir.join(NAMES[0]);
        std::fs::write(&program, "").unwrap();
        assert_eq!(
            look_in(&[std::env::temp_dir().join("nope"), dir.clone()]),
            Some(program)
        );
        std::fs::remove_dir_all(dir).unwrap();
    }
}
