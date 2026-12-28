#![allow(dead_code)]

use std::path::PathBuf;

use datajack::claude::Claude;

/// The stand-in for Claude, which cargo builds along with the tests.
pub fn fake_program() -> PathBuf {
    let name = format!("fake-claude{}", std::env::consts::EXE_SUFFIX);
    std::env::current_exe()
        .unwrap()
        .ancestors()
        .map(|dir| dir.join("examples").join(&name))
        .find(|p| p.is_file())
        .expect("run the tests with plain `cargo test`, which builds the stand-in")
}

pub fn fake(mode: &str) -> Claude {
    Claude::with_program(fake_program(), &[("FAKE_CLAUDE", mode)])
}
