//! Stories 16 and 17: asking for a book, and adding one's own.

mod common;

use common::{Desk, fresh_folder, library};
use datajack::teach::Level;
use datajack::ui::{Act, Section};
use ratatui::crossterm::event::{Event, KeyCode};

fn books(env: &[(&str, &str)]) -> Desk {
    let mut d = Desk::sized(env, 100, 60);
    d.app.books.shelves = library();
    d.press(KeyCode::F(2)).sees("Get the main ideas of a book");
    d
}

#[test]
fn a_full_read_uses_the_whole_text() {
    let mut d = books(&[("FAKE_DELAY", "200")]);
    d.typed("only one")
        .press(KeyCode::Tab)
        .typed("ann lone")
        .press(KeyCode::Enter);
    d.sees("Stop").wait();
    d.sees("Quick summary").sees("not checked against the book");
    d.sees("Full read").sees("much more of your Claude plan");
    assert!(!d.app.busy(), "nothing is spent before the learner chooses");
    d.press(KeyCode::Down)
        .press(KeyCode::Enter)
        .sees("Stop")
        .wait();
    d.sees("ONLY ONE").sees("by Ann Lone");
    d.sees("Made from: the full text, from Project Gutenberg");
    d.sees("Short overview")
        .sees("The only story.")
        .sees("Main ideas")
        .sees("First idea");
    d.sees("The detail of it.").sees_no("Pick your book");
}

#[test]
fn a_quick_summary_is_marked_and_the_whole_book_can_still_be_read() {
    let mut d = books(&[]);
    d.typed("only one").press(KeyCode::Enter).wait();
    d.press(KeyCode::Enter).wait();
    d.sees("Made from: Claude's memory, not checked against the book")
        .sees("As I remember it.")
        .sees_no("the full text, from");
    // The head of the summary, then Read the whole book.
    d.press(KeyCode::Tab).sees("►[ Read the whole book ]");
    d.press(KeyCode::Enter).wait();
    d.sees("Made from: the full text, from Project Gutenberg")
        .sees("The only story.")
        .sees_no("Claude's memory")
        .sees_no("Read the whole book");
}

#[test]
fn a_book_claude_does_not_remember_is_not_guessed_at() {
    let mut d = books(&[("FAKE_UNKNOWN_BOOK", "1")]);
    d.typed("only one").press(KeyCode::Enter).wait();
    d.press(KeyCode::Enter).wait();
    d.sees("does not know this book well enough")
        .sees("► Full read")
        .sees_no("Try again");
    d.press(KeyCode::Enter).wait().sees("The only story.");
}

#[test]
fn the_learner_can_go_back_to_the_list_of_matches() {
    let mut d = books(&[]);
    d.typed("twice told").press(KeyCode::Enter).wait();
    d.press(KeyCode::Enter).sees("Quick summary");
    d.press(KeyCode::Tab)
        .press(KeyCode::Tab)
        .sees("►[ Pick another book ]");
    d.press(KeyCode::Enter)
        .sees("Pick your book")
        .sees_no("Quick summary");
}

#[test]
fn several_matches_are_offered_in_a_list() {
    let mut d = books(&[]);
    d.typed("twice told").press(KeyCode::Enter).wait();
    d.sees("Pick your book")
        .sees("by Nathaniel Hawthorne")
        .sees("by Bo Other, in French");
    d.press(KeyCode::Down).press(KeyCode::Enter);
    d.sees("Full read").sees_no("Pick your book");
    d.press(KeyCode::Down).press(KeyCode::Enter).wait();
    d.sees("TWICE TOLD AGAIN").sees("The second story.");
}

#[test]
fn a_match_without_text_leaves_the_others_to_pick_from() {
    let mut d = books(&[]);
    d.typed("twice told")
        .press(KeyCode::Enter)
        .wait()
        .press(KeyCode::Enter)
        .press(KeyCode::Down)
        .press(KeyCode::Enter)
        .wait();
    d.sees("has no text of it")
        .sees("Pick your book")
        .sees("Add your own file");
}

#[test]
fn a_book_that_is_not_in_the_library_comes_from_the_web() {
    let mut d = books(&[]);
    d.typed("known book").press(KeyCode::Enter).wait();
    d.sees("KNOWN BOOK")
        .sees("Made from: web pages about the book, not the book itself");
    d.sees("Where this came from").sees("1 web page");
    d.app.run(Act::Fold(Section::Sources));
    d.sees("The first page").sees_no("could not be reached");
    // The learner can also turn the library's matches down.
    d.press(KeyCode::Char('n')).press(KeyCode::Backspace);
    for _ in 0..12 {
        d.press(KeyCode::Backspace);
    }
    d.typed("twice told")
        .press(KeyCode::Enter)
        .wait()
        .press(KeyCode::Char('w'))
        .wait();
    d.sees("Made from: web pages");
}

#[test]
fn too_little_to_go_on_invites_the_learners_own_file() {
    let mut d = books(&[("FAKE_WEB", "thin")]);
    d.typed("nobody knows it").press(KeyCode::Enter).wait();
    d.sees("could not find enough for a fair summary")
        .sees("►[f] Add your own file");
    d.press(KeyCode::Enter)
        .sees("Choose a file from your computer");
}

#[test]
fn an_unreachable_library_is_mentioned() {
    let mut d = Desk::sized(&[], 100, 60);
    d.press(KeyCode::F(2))
        .typed("anything")
        .press(KeyCode::Enter)
        .wait();
    d.sees("Made from: web pages")
        .sees("Project Gutenberg could not be reached");
}

#[test]
fn a_topic_and_a_book_can_be_written_at_the_same_time() {
    let mut d = books(&[("FAKE_DELAY", "300")]);
    d.typed("only one").press(KeyCode::Enter).wait();
    d.press(KeyCode::Enter);
    d.press(KeyCode::F(1))
        .typed("topic")
        .press(KeyCode::Enter)
        .sees("Stop");
    d.wait()
        .sees("LEVEL1")
        .press(KeyCode::F(2))
        .sees("ONLY ONE");
}

#[test]
fn a_book_with_no_title_is_not_looked_for() {
    let mut d = books(&[]);
    d.press(KeyCode::Tab).typed("someone").press(KeyCode::Enter);
    assert!(!d.app.busy());
    d.typed("x");
    assert_eq!(d.app.books.title.text(), "x", "the title box is next");
}

#[test]
fn the_learners_own_file_is_picked_from_a_list() {
    let folder = fresh_folder();
    std::fs::create_dir_all(folder.join("shelf")).unwrap();
    std::fs::write(
        folder.join("shelf").join("my_story.txt"),
        "A story of my own.",
    )
    .unwrap();
    let mut d = books(&[]);
    d.press(KeyCode::Tab)
        .press(KeyCode::Tab)
        .press(KeyCode::Tab)
        .press(KeyCode::Enter);
    d.sees("EPUB")
        .sees("PDF")
        .sees("plain text")
        .sees("will be sent to Claude");

    d.typed(&folder.display().to_string()).press(KeyCode::Enter);
    d.sees("shelf")
        .sees("There are no book files in this folder.");
    d.press(KeyCode::Down)
        .press(KeyCode::Enter)
        .sees("my_story.txt");
    d.press(KeyCode::Down).press(KeyCode::Enter);
    d.sees("►[u] Summarise this book")
        .sees("will be sent to Claude");
    assert!(!d.app.busy(), "nothing is sent before the learner says so");
    d.press(KeyCode::Enter).wait();
    d.sees("MY STORY")
        .sees("Made from: the full text, from your own file")
        .sees("A story of my own.");
}

#[test]
fn a_bad_file_says_why_and_another_can_be_chosen() {
    let folder = fresh_folder();
    std::fs::create_dir_all(&folder).unwrap();
    let bad = folder.join("bad file.pdf");
    std::fs::write(&bad, "not a pdf").unwrap();
    let good = folder.join("good.txt");
    std::fs::write(&good, "A fine book.").unwrap();
    let mut d = books(&[]);
    d.press(KeyCode::Esc).app.go(datajack::ui::Screen::Books);
    for _ in 0..3 {
        d.press(KeyCode::Tab);
    }
    d.press(KeyCode::Enter);
    // Dragging a file in pastes its place in quotes.
    d.app.event(Event::Paste(format!("\"{}\"", bad.display())));
    d.press(KeyCode::Enter).press(KeyCode::Enter).wait();
    d.sees("This file cannot be read")
        .sees("damaged")
        .sees("Choose another file");
    // The old place is selected, so pasting replaces it.
    d.app.event(Event::Paste(good.display().to_string()));
    d.press(KeyCode::Enter)
        .press(KeyCode::Enter)
        .wait()
        .sees("A fine book.");
}

#[test]
fn a_book_screen_still_works_in_a_small_window() {
    let mut d = Desk::sized(&[], 44, 12);
    d.app.books.shelves = library();
    d.press(KeyCode::F(2))
        .typed("twice told")
        .press(KeyCode::Enter)
        .wait();
    d.sees("► Twice Told")
        .press(KeyCode::Down)
        .sees("► Twice Told Again");
    d.press(KeyCode::Enter).sees("► Quick summary");
    d.press(KeyCode::Down).sees("► Full read");
    d.press(KeyCode::Enter).wait().sees("TWICE TOLD AGAIN");
}

#[test]
fn a_book_is_summed_up_for_the_level_in_use() {
    let mut d = books(&[]);
    d.app.settings.level = Level::Elite;
    d.typed("known book").press(KeyCode::Enter).wait();
    d.sees("Level 5 of 5: Elite");
    assert_eq!(d.app.books.summary.as_ref().unwrap().level, Level::Elite);
}
