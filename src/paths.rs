//! Where DataJack keeps its own files on the learner's computer.

use std::path::PathBuf;

/// The folder for settings and downloaded catalogs. `DATAJACK_HOME` overrides it.
pub fn home() -> PathBuf {
    if let Some(dir) = std::env::var_os("DATAJACK_HOME").filter(|d| !d.is_empty()) {
        return PathBuf::from(dir);
    }
    dirs::data_local_dir()
        .unwrap_or_else(std::env::temp_dir)
        .join("DataJack")
}
