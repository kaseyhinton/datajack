//! Finding a file on this computer.

use std::path::{Path, PathBuf};

use super::input::TextInput;
use crate::books::ENDINGS;

/// A folder, or a file of a type that works.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub name: String,
    pub path: PathBuf,
    pub is_folder: bool,
}

#[derive(Default)]
pub struct Picker {
    /// The file's place, typed, pasted or taken from the list.
    pub path: TextInput,
    /// The open folder. None for the list of drives.
    pub folder: Option<PathBuf>,
    pub entries: Vec<Entry>,
}

impl Picker {
    /// Opens the folder where book files most likely are, the first time.
    pub fn open_first(&mut self) {
        if self.folder.is_none() && self.entries.is_empty() {
            let start = dirs::download_dir()
                .filter(|d| d.is_dir())
                .or_else(dirs::home_dir);
            self.open(start);
        }
    }

    pub fn refresh(&mut self) {
        self.open(self.folder.clone());
    }

    pub fn open(&mut self, folder: Option<PathBuf>) {
        self.entries = match &folder {
            Some(dir) => list(dir),
            None => drives(),
        };
        self.folder = folder;
    }

    /// The place in the box as a path, however it was written.
    pub fn chosen(&self) -> Option<PathBuf> {
        let text = self.path.text();
        let path = plain_path(&text)?;
        let from = self.folder.clone().unwrap_or_default();
        Some(from.join(path))
    }
}

/// Undoes what terminals do to a file that is dragged in: quotes, "file://" and "\ ".
fn plain_path(text: &str) -> Option<PathBuf> {
    let text = text.trim();
    let text = text.strip_prefix("& ").unwrap_or(text);
    let quoted = ['"', '\'']
        .iter()
        .find_map(|q| text.strip_prefix(*q).and_then(|t| t.strip_suffix(*q)));
    let mut text = quoted.unwrap_or(text).to_string();
    if let Some(rest) = text.strip_prefix("file://") {
        text = rest.replace("%20", " ");
        if cfg!(windows) {
            text = text.trim_start_matches('/').to_string();
        }
    }
    if !cfg!(windows) && quoted.is_none() {
        text = text.replace("\\ ", " ");
    }
    if text.is_empty() {
        return None;
    }
    if let Some(rest) = text.strip_prefix('~') {
        let rest = rest.trim_start_matches(['/', '\\']);
        return dirs::home_dir().map(|home| home.join(rest));
    }
    Some(PathBuf::from(text))
}

fn list(dir: &Path) -> Vec<Entry> {
    let up = Entry {
        name: "Up one folder".into(),
        // Above the top of a drive is the list of drives.
        path: dir.parent().map(Path::to_path_buf).unwrap_or_default(),
        is_folder: true,
    };
    let mut entries: Vec<Entry> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| {
            let name = e.file_name().to_string_lossy().into_owned();
            let path = e.path();
            let is_folder = path.is_dir();
            let works = path
                .extension()
                .is_some_and(|x| ENDINGS.contains(&x.to_string_lossy().to_lowercase().as_str()));
            let shown = !name.starts_with(['.', '$']) && (is_folder || works);
            shown.then_some(Entry {
                name,
                path,
                is_folder,
            })
        })
        .collect();
    // Files first: they are what the learner came for.
    entries.sort_by_key(|e| (e.is_folder, e.name.to_lowercase()));
    if dir.parent().is_some() || cfg!(windows) {
        entries.insert(0, up);
    }
    entries
}

fn drives() -> Vec<Entry> {
    if !cfg!(windows) {
        return list(Path::new("/"));
    }
    ('A'..='Z')
        .map(|letter| format!("{letter}:\\"))
        .filter(|d| Path::new(d).exists())
        .map(|d| Entry {
            path: PathBuf::from(&d),
            name: d,
            is_folder: true,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn understands_the_ways_a_dragged_file_arrives() {
        let p = |t: &str| plain_path(t).unwrap();
        assert_eq!(
            p(" \"C:\\My Books\\a.pdf\" "),
            Path::new("C:\\My Books\\a.pdf")
        );
        assert_eq!(
            p("& 'C:\\My Books\\a.pdf'"),
            Path::new("C:\\My Books\\a.pdf")
        );
        assert_eq!(p("~/a.txt"), dirs::home_dir().unwrap().join("a.txt"));
        assert_eq!(plain_path("  "), None);
        assert_eq!(plain_path("\"\""), None);
        if cfg!(windows) {
            assert_eq!(
                p("file:///C:/My%20Books/a.pdf"),
                Path::new("C:/My Books/a.pdf")
            );
        } else {
            assert_eq!(p("/my\\ books/a.pdf"), Path::new("/my books/a.pdf"));
        }
    }

    #[test]
    fn lists_books_before_folders_and_leaves_the_rest_out() {
        let dir = std::env::temp_dir().join(format!("datajack-picker-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("more")).unwrap();
        for name in ["b.PDF", "a.epub", "photo.jpg", ".hidden.txt"] {
            std::fs::write(dir.join(name), "x").unwrap();
        }
        let names: Vec<String> = list(&dir).into_iter().map(|e| e.name).collect();
        assert_eq!(names, ["Up one folder", "a.epub", "b.PDF", "more"]);
        std::fs::remove_dir_all(dir).unwrap();
    }
}
