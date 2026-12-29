//! What the learner sees and can do, on a pretend screen.

mod common;

use common::Desk;
use ratatui::crossterm::event::{Event, KeyCode};

#[test]
fn a_topic_is_explained_under_its_name() {
    let mut d = Desk::new(&[("FAKE_DELAY", "200")]);
    d.sees("What do you want to learn about?");
    d.typed("test topic").press(KeyCode::Enter);
    d.sees("search the web").sees("Stop");
    d.wait()
        .sees("TEST TOPIC")
        .sees("One small idea")
        .sees_no("Stop");
}

#[test]
fn an_empty_topic_does_nothing() {
    let mut d = Desk::new(&[]);
    d.typed("   ").press(KeyCode::Enter);
    assert!(!d.app.busy());
}

#[test]
fn stopping_makes_way_for_a_different_topic() {
    let mut d = Desk::new(&[("FAKE_DELAY", "20000")]);
    d.typed("first").press(KeyCode::Enter).press(KeyCode::Esc);
    assert!(!d.app.busy());
    d.sees("first")
        .typed("second")
        .sees("second")
        .sees_no("first");
}

#[test]
fn a_problem_says_what_to_do_and_can_be_tried_again() {
    let mut d = Desk::new(&[("FAKE_CLAUDE", "limit")]);
    d.typed("anything").press(KeyCode::Enter).wait();
    d.sees("Something went wrong")
        .sees("limit of your Claude plan")
        .sees("Try again after that");
    d.press(KeyCode::Char('r'));
    assert!(d.app.busy());
}

#[test]
fn a_long_explanation_scrolls_in_a_small_window() {
    let mut d = Desk::sized(&[("FAKE_WORDS", "190")], 50, 14);
    d.typed("x").press(KeyCode::Enter).wait();
    d.press(KeyCode::Char('a')).sees("TEST TOPIC").sees("█");
    for _ in 0..2 {
        d.press(KeyCode::PageDown);
        d.screen();
    }
    d.sees_no("TEST TOPIC").sees("quite easily.");
}

#[test]
fn pasting_goes_into_the_box() {
    let mut d = Desk::new(&[]);
    d.app.event(Event::Paste("black\nholes".into()));
    d.sees("black holes");
}

#[test]
fn quitting_does_not_leave_claude_running() {
    let mut d = Desk::new(&[("FAKE_DELAY", "20000")]);
    d.typed("x").press(KeyCode::Enter);
    std::thread::sleep(std::time::Duration::from_millis(200));
    let start = std::time::Instant::now();
    d.app.shut_down();
    assert!(start.elapsed() < std::time::Duration::from_secs(2));
}

#[test]
fn a_missing_sign_in_shows_the_steps_until_claude_is_ready() {
    let mode = std::env::temp_dir().join(format!("datajack-mode-{}", std::process::id()));
    std::fs::write(&mode, "signed-out").unwrap();
    let mut d = Desk::new(&[("FAKE_CLAUDE", &format!("@{}", mode.display()))]);
    d.app.check_claude();
    d.wait()
        .sees("not signed in")
        .sees("claude auth login")
        .sees_no("install.");
    d.press(KeyCode::Char('c')).wait().sees("not ready yet");
    std::fs::write(&mode, "write").unwrap();
    d.press(KeyCode::Enter)
        .wait()
        .sees("What do you want to learn about?");
    std::fs::remove_file(mode).unwrap();
}

#[test]
fn losing_the_sign_in_part_way_keeps_the_topic() {
    let mut d = Desk::new(&[("FAKE_CLAUDE", "signed-out")]);
    d.typed("volcanoes")
        .press(KeyCode::Enter)
        .wait()
        .sees("claude auth login");
    assert_eq!(d.app.topic.text(), "volcanoes");
}

#[test]
fn a_missing_claude_shows_how_to_install_it() {
    let claude = datajack::claude::Claude::with_program("no-such-folder/claude", &[]);
    let mut d = Desk::new(&[]);
    d.app = datajack::ui::App::new(claude, datajack::ui::Colors::Full, common::fresh_store());
    d.app.check_claude();
    d.wait()
        .sees("not installed")
        .sees("https://claude.ai/install")
        .sees_no("auth login");
}

#[test]
fn going_deeper_and_back_up() {
    let mut d = Desk::new(&[]);
    d.typed("x").press(KeyCode::Enter).wait();
    d.sees("Level 1 of 5")
        .sees("LEVEL1")
        .sees("Go deeper")
        .sees_no("Simpler version");
    for level in 2..=5 {
        d.press(KeyCode::Char('d')).wait();
        d.sees(&format!("Level {level} of 5"))
            .sees(&format!("LEVEL{level}"))
            .sees("TEST TOPIC");
    }
    d.sees_no("Go deeper").press(KeyCode::Char('d'));
    assert!(!d.app.busy(), "there is nothing below level 5");
    // Versions already read come back at once.
    d.press(KeyCode::Char('s'));
    assert!(!d.app.busy());
    d.sees("LEVEL4").sees("Go deeper");
}

#[test]
fn a_problem_on_the_way_down_keeps_the_open_version() {
    let mode = std::env::temp_dir().join(format!("datajack-deep-{}", std::process::id()));
    std::fs::write(&mode, "write").unwrap();
    let mut d = Desk::new(&[("FAKE_CLAUDE", &format!("@{}", mode.display()))]);
    d.typed("x").press(KeyCode::Enter).wait();
    std::fs::write(&mode, "limit").unwrap();
    d.press(KeyCode::Char('d'))
        .wait()
        .sees("Something went wrong")
        .sees("LEVEL1");
    std::fs::write(&mode, "write").unwrap();
    d.press(KeyCode::Char('r'))
        .wait()
        .sees("LEVEL2")
        .sees_no("Something went wrong");
    std::fs::remove_file(mode).unwrap();
}

#[test]
fn a_letter_moves_to_the_topic_box_without_typing_itself() {
    let mut d = Desk::new(&[]);
    d.typed("x").press(KeyCode::Enter).wait();
    d.typed("new").sees("ew").sees_no("new");
}

#[test]
fn the_level_stays_in_sight_while_scrolling() {
    let mut d = Desk::sized(&[("FAKE_WORDS", "290")], 50, 14);
    d.typed("x")
        .press(KeyCode::Enter)
        .wait()
        .press(KeyCode::Char('d'))
        .wait();
    for _ in 0..9 {
        d.press(KeyCode::PageDown);
        d.screen();
    }
    d.sees_no("of 5").sees("Level 2");
}

#[test]
fn the_chosen_level_is_used_for_the_next_topic() {
    let mut d = Desk::new(&[]);
    d.typed("first").press(KeyCode::Enter).wait().sees("LEVEL1");

    d.press(KeyCode::F(3))
        .sees("How deep do you want to go?")
        .sees("Plain words  (your level)");
    for level in datajack::teach::Level::ALL {
        d.sees(level.name()).sees(level.who());
    }
    d.press(KeyCode::Down)
        .press(KeyCode::Down)
        .press(KeyCode::Enter);
    d.sees("LEVEL1").sees("Level 1 of 5");

    d.typed("second")
        .press(KeyCode::Enter)
        .wait()
        .sees("LEVEL3")
        .sees("Level 3 of 5");
    d.sees("Simpler version")
        .press(KeyCode::Char('s'))
        .wait()
        .sees("LEVEL2");

    // The level can also be changed with a number, at any time.
    d.press(KeyCode::F(3)).press(KeyCode::Char('5'));
    d.typed("third").press(KeyCode::Enter).wait().sees("LEVEL5");
}

#[test]
fn looking_at_the_levels_does_not_disturb_a_topic_being_written() {
    let mut d = Desk::new(&[("FAKE_DELAY", "300")]);
    d.typed("x")
        .press(KeyCode::Enter)
        .press(KeyCode::F(3))
        .sees("How deep")
        .sees_no("Stop");
    d.wait()
        .sees("How deep")
        .press(KeyCode::Esc)
        .sees("LEVEL1")
        .sees("►[→] Next step");
}

#[test]
fn the_level_is_remembered_but_going_deeper_does_not_change_it() {
    let store = common::fresh_store();
    let open = || {
        let mut d = Desk::new(&[]);
        let claude = datajack::claude::Claude::with_program(
            common::fake_program(),
            &[("FAKE_CLAUDE", "write")],
        );
        d.app = datajack::ui::App::new(claude, datajack::ui::Colors::Full, store.clone());
        d.app.settings.motion = datajack::ui::Motion::Off;
        d
    };
    let mut d = open();
    d.press(KeyCode::F(3)).press(KeyCode::Char('2'));
    d.typed("x")
        .press(KeyCode::Enter)
        .wait()
        .press(KeyCode::Char('d'))
        .wait()
        .sees("LEVEL3");

    let mut d = open();
    d.typed("y").press(KeyCode::Enter).wait().sees("LEVEL2");
}

#[test]
fn the_pages_used_are_listed_and_open_in_the_browser() {
    use std::sync::Mutex;
    static OPENED: Mutex<Vec<String>> = Mutex::new(Vec::new());
    let mut d = Desk::new(&[]);
    d.app.browser = |url| {
        OPENED.lock().unwrap().push(url.into());
        Ok(())
    };
    d.typed("x").press(KeyCode::Enter).wait();
    d.sees("Where this came from")
        .sees("The first page")
        .sees("Page two")
        .sees_no("Made up");
    d.press(KeyCode::Char('2'))
        .sees("Opened in your web browser: Page two");
    d.press(KeyCode::Up).press(KeyCode::Enter);
    assert_eq!(
        *OPENED.lock().unwrap(),
        ["https://two.example/b", "https://one.example/a"]
    );
}

#[test]
fn an_answer_that_was_not_researched_is_marked() {
    let mut d = Desk::new(&[("FAKE_WEB", "down")]);
    d.typed("x").press(KeyCode::Enter).wait();
    d.sees("Not researched on the web")
        .sees("could not be reached")
        .sees_no("Where this came");
    let mut d = Desk::new(&[("FAKE_WEB", "empty")]);
    d.typed("x").press(KeyCode::Enter).wait();
    d.sees("Not researched on the web")
        .sees("Nothing useful was found");
}

#[test]
fn the_screen_says_when_it_is_searching() {
    let mut d = Desk::new(&[("FAKE_WEB_DELAY", "600")]);
    d.typed("x").press(KeyCode::Enter);
    std::thread::sleep(std::time::Duration::from_millis(300));
    d.app.catch_up();
    d.sees("Searching the web for: test words");
    d.wait().sees_no("Searching the web");
}
