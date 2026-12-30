//! Review games on a topic or a book that was compacted.

mod common;

use common::{Desk, fake_program, fresh_store};
use datajack::claude::Claude;
use datajack::history::{History, now};
use datajack::settings::Store;
use datajack::ui::{App, Colors, Motion, Screen, Section};
use ratatui::crossterm::event::KeyCode;

const DAY: u64 = 86_400;

fn open(store: &Store, env: &[(&str, &str)]) -> Desk {
    let mut all = vec![("FAKE_CLAUDE", "write")];
    all.extend(env);
    let mut d = Desk::sized(&[], 100, 60);
    d.app = App::new(
        Claude::with_program(fake_program(), &all),
        Colors::Full,
        store.clone(),
    );
    d.app.clipboard = |_| Ok(());
    d.app.settings.motion = Motion::Off;
    d.app.settings.level = datajack::teach::Level::Elementary;
    d
}

/// A topic that was compacted just now, with its short summary on screen.
fn compacted(store: &Store, env: &[(&str, &str)]) -> Desk {
    let mut d = open(store, env);
    d.typed("topic").press(KeyCode::Enter).wait();
    d.press(KeyCode::Char('m')).wait().sees("The main point.");
    d
}

/// Makes it look as if the only saved session was compacted some days ago.
fn days_later(store: &Store, days: u64) {
    let history = History::new(store.sessions());
    let mut session = history.list().remove(0);
    let back = |at: u64| at - days * DAY;
    session.compacted = back(session.compacted);
    session.reviews.iter_mut().for_each(|r| r.at = back(r.at));
    history.save(&session).unwrap();
}

fn scores(store: &Store) -> Vec<u8> {
    let sessions = History::new(store.sessions()).list();
    sessions[0].reviews.iter().map(|r| r.score).collect()
}

fn answer(d: &mut Desk, text: &str) {
    d.typed(text).press(KeyCode::Enter);
}

#[test]
fn a_topic_due_for_review_hides_its_summary_and_offers_the_games_first() {
    let store = fresh_store();
    let mut d = compacted(&store, &[]);
    d.sees("Review games")
        .sees("[1] Dead Sector Recovery")
        .sees("[2] Blackout")
        .sees("[3] Firewall")
        .sees("[4] Uplink")
        .sees("[5] Trojan")
        .sees("Best played in 16 hours");
    d.app.shut_down();
    let mut d = open(&store, &[]);
    d.press(KeyCode::F(3)).sees_no("ready for a review game");
    d.app.shut_down();

    days_later(&store, 1);
    let mut d = open(&store, &[]);
    d.press(KeyCode::F(3))
        .sees("One is ready for a review game.")
        .sees("compacted, due for review");
    d.press(KeyCode::Enter)
        .sees("Time for a review.")
        .sees("[+] The main points")
        .sees_no("■ The main point.")
        .sees("► [1] Dead Sector Recovery");
    // It can still be read first.
    d.press(KeyCode::Char('c')).sees("■ The main point.");
}

#[test]
fn a_damaged_file_is_restored_word_by_word() {
    let store = fresh_store();
    let mut d = compacted(&store, &[]);
    d.press(KeyCode::Char('1')).wait().press(KeyCode::Enter);
    d.sees("DEAD SECTOR RECOVERY")
        .sees("Sector 1 of 3. Damage: light.")
        .sees("FILE INTEGRITY 0%")
        .sees("One small i▓▓a fits into ten p░░░n words quite ea░░ly.")
        .sees_no("idea");
}

#[test]
fn right_wrong_and_unknown_words_score_differently() {
    let store = fresh_store();
    let mut d = compacted(&store, &[]);
    d.press(KeyCode::Char('1')).wait().press(KeyCode::Enter);
    // Right at once, forgiving a slip.
    answer(&mut d, "The Idea");
    d.sees("RESTORED: idea").sees("FILE INTEGRITY 33%");
    d.press(KeyCode::Enter).sees("Sector 2 of 3");
    // Right the second time. What was typed is replaced.
    answer(&mut d, "purple");
    d.sees("One more try");
    answer(&mut d, "plain");
    d.sees("RESTORED: plain").sees("FILE INTEGRITY 50%");
    d.press(KeyCode::Enter);
    // Wrong twice.
    answer(&mut d, "x");
    answer(&mut d, "y");
    d.sees("LOST. The word was: easily").press(KeyCode::Enter);
    d.sees("SECTORS STILL DEAD")
        .sees("■ idea: restored")
        .sees("◧ plain: restored the second time")
        .sees("□ easily: lost");
    assert_eq!(scores(&store), [50]);
    d.press(KeyCode::Enter)
        .sees("Last time: 50%.")
        .sees("■ The main point.");
    assert_eq!(d.app.screen, Screen::Learn);
}

fn restore(d: &mut Desk) {
    d.press(KeyCode::Char('1')).wait().press(KeyCode::Enter);
    for word in ["idea", "plain", "easily"] {
        answer(d, word);
        d.press(KeyCode::Enter);
    }
    d.sees("SECTORS RECOVERED").press(KeyCode::Enter);
}

#[test]
fn every_restored_file_is_more_damaged_the_next_time_up_to_the_joining_words() {
    let store = fresh_store();
    let mut d = compacted(&store, &[]);
    restore(&mut d);
    restore(&mut d);
    d.press(KeyCode::Char('1')).wait().press(KeyCode::Enter);
    d.sees("Sector 1 of 4. Damage: severe.")
        .sees("One small ▓▓▓▓");
    answer(&mut d, "x");
    d.sees("One small i▓▓▓ fits ░░░░░░ ten").press(KeyCode::Tab);
    d.press(KeyCode::Tab).press(KeyCode::Enter).sees("LOST");
    d.press(KeyCode::Enter)
        .sees("Which word joins these ideas?")
        .sees("[1] into")
        .sees("[2] onto");
    d.press(KeyCode::Char('1')).sees("RESTORED: into");
    d.press(KeyCode::Enter);
    assert_eq!(scores(&store), [100, 100]);
}

#[test]
fn a_joining_word_gets_only_one_try() {
    let store = fresh_store();
    let mut d = compacted(&store, &[]);
    restore(&mut d);
    restore(&mut d);
    d.press(KeyCode::Char('1')).wait().press(KeyCode::Enter);
    answer(&mut d, "idea");
    d.press(KeyCode::Enter).press(KeyCode::Down);
    d.press(KeyCode::Enter).sees("LOST. The word was: into");
}

#[test]
fn a_memory_is_compared_with_every_point() {
    let store = fresh_store();
    let mut d = compacted(&store, &[]);
    d.press(KeyCode::Char('2'))
        .sees("Write down all of it.")
        .sees_no("The main point.");
    // Enter starts a new line, and letters are only letters.
    d.typed("partly this")
        .press(KeyCode::Enter)
        .typed("and wrong b");
    d.sees("partly this").sees("and wrong b");
    assert!(!d.app.busy());
    d.press(KeyCode::Esc).press(KeyCode::Enter);
    d.sees("Rebuilding the file from your memory").wait();
    d.sees("POWER RESTORED.")
        .sees("MEMORY 83%")
        .sees("■ The main point.")
        .sees("◧ Covers 0 answers.")
        .sees("Missing: The second half.")
        .sees("Bad data")
        .sees("You mixed this up.");
    assert_eq!(scores(&store), [83]);
}

#[test]
fn null_attacks_three_times_and_the_verdict_goes_to_the_notes() {
    let store = fresh_store();
    let mut d = compacted(&store, &[]);
    d.typed("omy own").press(KeyCode::Esc);
    d.press(KeyCode::Char('3')).sees("Your claim");
    answer(&mut d, "why is that");
    d.wait()
        .sees("That will not hold a wall")
        .sees("That is a question.")
        .sees("why is that");
    d.app.play.as_mut().unwrap().input.clear();
    answer(&mut d, "ideas are small");
    d.sees("Looking for a way in").wait();
    d.sees("Layer 1 of 3: Assumption")
        .sees("Attack 1?")
        .sees("not checked on the web");
    answer(&mut d, "held by this");
    d.wait()
        .sees("HELD  Judged held.")
        .sees("Layer 2 of 3: Counter-example")
        .sees("Attack 2?");
    answer(&mut d, "cracked a bit");
    d.wait().sees("Layer 3 of 3: Evidence");
    // Giving in is an answer too.
    d.press(KeyCode::Tab)
        .press(KeyCode::Tab)
        .press(KeyCode::Enter);
    d.wait()
        .sees("FIREWALL BREACHED")
        .sees("FIREWALL 50%")
        .sees("This part held.")
        .sees("BREACHED  Judged broken.")
        .sees_no("Broke\n");
    assert_eq!(scores(&store), [50]);
    d.press(KeyCode::Enter)
        .sees("my own")
        .sees("Firewall, on my claim: ideas are small")
        .sees("Held: This part held.")
        .sees("Still open: Go and find this out.");
    let saved = History::new(store.sessions()).list();
    assert!(saved[0].notes.starts_with("my own\n\nFirewall"));
}

#[test]
fn a_game_left_part_way_goes_on_and_a_new_question_ends_it() {
    let mut d = compacted(&fresh_store(), &[]);
    d.press(KeyCode::Char('1')).wait().press(KeyCode::Enter);
    answer(&mut d, "idea");
    d.press(KeyCode::Enter).sees("Sector 2 of 3");
    d.press(KeyCode::Esc).sees("Review games");
    d.press(KeyCode::Char('1')).sees("Sector 2 of 3");
    assert!(!d.app.busy(), "nothing is asked again");
    d.press(KeyCode::Esc);
    d.press(KeyCode::Char('m'))
        .typed("kmore")
        .press(KeyCode::Enter);
    d.wait();
    assert!(d.app.play.is_none());
}

#[test]
fn a_game_belongs_to_the_menu_entry_its_topic_was_opened_from() {
    let store = fresh_store();
    compacted(&store, &[]).app.shut_down();
    days_later(&store, 2);
    let mut d = open(&store, &[]);
    d.press(KeyCode::F(3)).press(KeyCode::Enter);
    d.press(KeyCode::Char('2')).sees("[Saved]");
    d.typed("full")
        .press(KeyCode::Tab)
        .press(KeyCode::Enter)
        .wait();
    d.sees("Next review: in 3 days.");
    d.press(KeyCode::Enter)
        .sees("[Saved]")
        .sees("■ The main point.");
    assert!(!d.app.is_folded(Screen::Learn, Section::Main));
    d.press(KeyCode::Esc)
        .sees("►Saved")
        .sees_no("due for review");
    let session = History::new(store.sessions()).list().remove(0);
    assert!(!session.is_due(now()) && session.is_due(now() + 3 * DAY));
}

#[test]
fn a_book_can_be_played_too() {
    let mut d = open(&fresh_store(), &[]);
    d.app.books.shelves = common::library();
    d.press(KeyCode::F(2))
        .typed("only one")
        .press(KeyCode::Enter);
    d.wait().press(KeyCode::Enter).wait();
    d.press(KeyCode::Char('m')).wait().sees("Review games");
    d.press(KeyCode::Char('3')).sees("[Books]");
    answer(&mut d, "a claim");
    d.wait().sees("Attack 1?").press(KeyCode::Esc);
    assert_eq!(d.app.screen, Screen::Books);
}

#[test]
fn a_game_can_be_stopped_and_can_fail_without_losing_what_was_typed() {
    let mode = std::env::temp_dir().join(format!("datajack-game-{}", std::process::id()));
    std::fs::write(&mode, "write").unwrap();
    let env = format!("@{}", mode.display());
    let mut d = compacted(&fresh_store(), &[("FAKE_CLAUDE", &env)]);
    std::fs::write(&mode, "slow").unwrap();
    d.press(KeyCode::Char('2')).typed("full of it");
    d.press(KeyCode::Tab).press(KeyCode::Enter);
    d.press(KeyCode::Esc).sees("full of it").sees("Send it");
    std::fs::write(&mode, "limit").unwrap();
    d.press(KeyCode::Tab).press(KeyCode::Enter).wait();
    d.sees("limit of your Claude plan").sees("full of it");
    std::fs::write(&mode, "write").unwrap();
    d.press(KeyCode::Enter).wait().sees("POWER RESTORED.");
    std::fs::remove_file(mode).unwrap();
}

#[test]
fn orders_come_before_a_game_and_a_word_after_it_but_nothing_in_between() {
    let store = fresh_store();
    let mut d = compacted(&store, &[]);
    d.press(KeyCode::Char('1'))
        .sees("Incoming message")
        .sees("HANK   Operator. This is Hank.")
        .sees("Your file is \"Test topic\".")
        .sees("Jack in")
        .sees_no("Sector 1");
    d.press(KeyCode::Enter)
        .sees("Sector 1 of 3")
        .sees_no("HANK");
    for word in ["idea", "plain", "easily"] {
        answer(&mut d, word);
        d.sees_no("HANK").press(KeyCode::Enter);
    }
    d.sees("SECTORS RECOVERED.")
        .sees("HANK   The file is clean.")
        .press(KeyCode::Enter);
    // The next game goes on with the story, also on another day.
    d.press(KeyCode::Char('2'))
        .sees("Good, you came back.")
        .sees("PATCH");
    d.app.shut_down();
    let mut d = open(&store, &[]);
    d.press(KeyCode::F(3)).press(KeyCode::Enter);
    d.press(KeyCode::Char('3')).sees("Good, you came back.");
}

#[test]
fn a_message_is_typed_out_and_enter_only_shows_the_rest() {
    let mut d = compacted(&fresh_store(), &[]);
    d.app.settings.motion = Motion::Full;
    d.press(KeyCode::Char('2')).sees("Incoming message");
    d.sees_no("Write down all of it.");
    d.press(KeyCode::Enter).sees("Write down all of it.");
    assert!(d.app.play.as_ref().unwrap().input.is_blank());
}

#[test]
fn games_ask_about_the_summary_unless_the_learner_wants_the_whole_lesson() {
    let mut d = compacted(&fresh_store(), &[]);
    d.sees("They ask about the short summary.")
        .sees("[l] Play on the full lesson instead");
    // Only the lesson has the word LEVEL1 in it.
    d.press(KeyCode::Char('1')).wait().press(KeyCode::Enter);
    d.sees("Test topic, from the short summary")
        .sees("i▓▓a fits")
        .sees_no("LEVEL1");
    d.press(KeyCode::Esc).press(KeyCode::Char('l'));
    d.sees("They ask about the full lesson.")
        .sees("[l] Play on the short summary instead");
    // Another choice is another game.
    d.press(KeyCode::Char('1')).wait().press(KeyCode::Enter);
    d.sees("Test topic, from the full lesson").sees("LEVEL1");
    d.press(KeyCode::Esc).press(KeyCode::Char('2'));
    d.typed("full")
        .press(KeyCode::Tab)
        .press(KeyCode::Enter)
        .wait();
    d.sees("■ An idea of the lesson.")
        .sees_no("The main point.")
        .sees("MEMORY 100%");
}

#[test]
fn a_damaged_file_is_ready_from_the_start_and_needs_no_claude() {
    let store = fresh_store();
    compacted(&store, &[]).app.shut_down();
    // From here on, Claude does nothing but fail.
    let mut d = open(&store, &[("FAKE_CLAUDE", "crash")]);
    d.press(KeyCode::F(3)).press(KeyCode::Enter);
    for source in ["the short summary", "the full lesson"] {
        d.press(KeyCode::Char('1')).sees("Jack in");
        assert!(!d.app.busy(), "nothing is asked");
        d.press(KeyCode::Enter).sees(source);
        for word in ["idea", "plain", "easily"] {
            answer(&mut d, word);
            d.press(KeyCode::Enter);
        }
        d.sees("SECTORS RECOVERED.").press(KeyCode::Enter);
        d.press(KeyCode::Char('l'));
    }
    assert_eq!(scores(&store), [100, 100]);
}

#[test]
fn a_learner_who_is_quicker_than_claude_waits_with_their_orders() {
    let mut d = open(&fresh_store(), &[("FAKE_DELAY", "300")]);
    d.typed("topic").press(KeyCode::Enter).wait();
    d.press(KeyCode::Char('m'));
    let start = std::time::Instant::now();
    while !d.screen().contains("Review games") {
        assert!(start.elapsed().as_secs() < 20, "no short summary");
        d.app.catch_up();
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    d.sees("Getting it ready.").press(KeyCode::Char('1'));
    d.sees("This is Hank.").sees("Scanning the file");
    // Leaving does not stop it.
    d.press(KeyCode::Esc).sees("Review games");
    assert!(d.app.busy());
    d.press(KeyCode::Char('1')).sees("Scanning the file");
    d.wait().sees("Jack in").sees("This is Hank.");
}

#[test]
fn what_was_prepared_is_kept_for_a_topic_that_was_left() {
    let store = fresh_store();
    let mut d = open(&store, &[("FAKE_DELAY", "300")]);
    d.typed("topic").press(KeyCode::Enter).wait();
    d.press(KeyCode::Char('m'));
    let start = std::time::Instant::now();
    while !d.screen().contains("Review games") {
        assert!(start.elapsed().as_secs() < 20, "no short summary");
        d.app.catch_up();
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    d.typed("nsecond").press(KeyCode::Enter).wait();
    let sessions = History::new(store.sessions()).list();
    let ready: Vec<bool> = sessions.iter().map(|s| s.bank.is_full()).collect();
    assert_eq!(ready, [false, true], "the newest one is first");
}

#[test]
fn a_topic_from_before_is_prepared_when_it_is_opened_and_trouble_shows_only_in_the_game() {
    let store = fresh_store();
    compacted(&store, &[]).app.shut_down();
    let history = History::new(store.sessions());
    let mut session = history.list().remove(0);
    session.bank = Default::default();
    history.save(&session).unwrap();

    let mode = std::env::temp_dir().join(format!("datajack-bank-{}", std::process::id()));
    std::fs::write(&mode, "limit").unwrap();
    let env = format!("@{}", mode.display());
    let mut d = open(&store, &[("FAKE_CLAUDE", &env)]);
    d.press(KeyCode::F(3)).press(KeyCode::Enter);
    assert!(d.app.busy());
    d.wait()
        .sees("Review games")
        .sees_no("limit of your Claude plan");
    d.press(KeyCode::Char('1')).wait();
    d.sees("limit of your Claude plan").sees("Try again");
    std::fs::write(&mode, "write").unwrap();
    d.press(KeyCode::Enter).wait().sees("Jack in");
    let saved = history.list().remove(0);
    assert!(saved.bank.is_full() && saved.used == session.used);
    std::fs::remove_file(mode).unwrap();
}

/// Whether the line on screen is one of the stand-in's lies.
fn is_lie(d: &mut Desk) -> bool {
    d.screen().contains("really fake")
}

#[test]
fn lies_are_found_and_put_right_without_claude() {
    let store = fresh_store();
    compacted(&store, &[]).app.shut_down();
    let mut d = open(&store, &[("FAKE_CLAUDE", "crash")]);
    d.press(KeyCode::F(3)).press(KeyCode::Enter);
    d.press(KeyCode::Char('5'))
        .sees("It is planting lies in it instead")
        .sees("Jack in");
    d.press(KeyCode::Enter).sees("Line 1 of 6.");
    let mut lies = 0;
    for _ in 0..6 {
        if is_lie(&mut d) {
            lies += 1;
            d.press(KeyCode::Char('2')).sees("You found one.");
            d.sees("What should it say instead of \"fake\"?");
            answer(&mut d, "sound");
            d.sees("DISINFECTED: sound");
        } else {
            d.press(KeyCode::Char('1'))
                .sees("CLEAN. It says just that.");
        }
        // Whatever it was, the true line and its reason stay on screen.
        d.sees("is really sound.").sees("Reason ");
        assert!(!is_lie(&mut d) && !d.app.busy());
        d.press(KeyCode::Enter);
    }
    assert!((2..=4).contains(&lies), "{lies}");
    d.sees("FILE CLEAN.").sees("FILE TRUST 100%");
    assert_eq!(scores(&store), [100]);
}

#[test]
fn a_lie_that_is_missed_or_not_put_right_costs_points() {
    let store = fresh_store();
    let mut d = compacted(&store, &[]);
    d.press(KeyCode::Char('5')).press(KeyCode::Enter);
    let (mut lies, mut points) = (0, 0);
    for _ in 0..6 {
        if !is_lie(&mut d) {
            // Taking a true line for a lie is as wrong as missing one.
            d.press(KeyCode::Char('2')).sees("FALSE ALARM.");
            d.press(KeyCode::Enter);
            continue;
        }
        lies += 1;
        if lies == 1 {
            d.press(KeyCode::Char('2'));
            answer(&mut d, "fake");
            d.sees("One more try: s▓▓▓d");
            answer(&mut d, "broken");
            points += 1;
            d.sees("CAUGHT, but it should say: sound");
        } else {
            d.press(KeyCode::Char('1'))
                .sees("MISSED. NULL had put \"fake\" where it says \"sound\".");
        }
        d.press(KeyCode::Enter);
    }
    d.sees("FILE STILL INFECTED.")
        .sees("a lie, found but not put right")
        .sees("clean, but you took it for a lie")
        .sees("a lie that got past you");
    assert_eq!(scores(&store), [100 * points / 18]);
}

#[test]
fn pip_asks_three_questions_and_what_came_across_goes_to_the_notes() {
    let store = fresh_store();
    let mut d = compacted(&store, &[]);
    d.press(KeyCode::Char('4'))
        .sees("Pip, first day, knows nothing about \"Test topic\".")
        .sees_no("The main point.");
    d.typed("pizza is good").press(KeyCode::Tab);
    d.press(KeyCode::Enter).sees("Pip is listening").wait();
    d.sees("Pip hears only static")
        .sees("That is not the topic.")
        .sees("pizza is good");
    d.app.play.as_mut().unwrap().input.clear();
    // Enter starts a new line in the explanation, and sends an answer.
    d.typed("full of ideas").press(KeyCode::Enter);
    assert!(!d.app.busy());
    d.typed("and reasons").press(KeyCode::Tab);
    d.press(KeyCode::Enter).wait();
    d.sees("CLEAR  Judged full.")
        .sees("Question 1 of 3: Why")
        .sees("Pip asks 1?");
    answer(&mut d, "partly this");
    d.wait()
        .sees("STATIC  Judged partly.")
        .sees("Question 2 of 3: Example")
        .sees("Pip asks 2?");
    answer(&mut d, "full answer");
    d.wait().sees("Question 3 of 3: What if");
    d.press(KeyCode::Tab)
        .press(KeyCode::Tab)
        .press(KeyCode::Enter);
    d.wait()
        .sees("MESSAGE RECEIVED.")
        .sees("SIGNAL 62%")
        .sees("I heard this much.")
        .sees("I do not know.")
        .sees("LOST  Judged none.");
    assert_eq!(scores(&store), [62]);
    d.press(KeyCode::Enter)
        .sees("Uplink, what Pip learnt from me: I heard this much.")
        .sees("To read again: Read about the reason.");
}

#[test]
fn a_call_to_pip_can_be_stopped_and_can_fail_without_losing_what_was_typed() {
    let mode = std::env::temp_dir().join(format!("datajack-pip-{}", std::process::id()));
    std::fs::write(&mode, "write").unwrap();
    let env = format!("@{}", mode.display());
    let mut d = compacted(&fresh_store(), &[("FAKE_CLAUDE", &env)]);
    d.press(KeyCode::Char('4')).typed("full of it");
    std::fs::write(&mode, "slow").unwrap();
    d.press(KeyCode::Tab).press(KeyCode::Enter);
    d.press(KeyCode::Esc).sees("full of it").sees("Send it");
    std::fs::write(&mode, "write").unwrap();
    d.press(KeyCode::Tab).press(KeyCode::Enter).wait();
    d.sees("Pip asks 1?").typed("full too");
    std::fs::write(&mode, "limit").unwrap();
    d.press(KeyCode::Enter).wait();
    d.sees("limit of your Claude plan").sees("full too");
    std::fs::write(&mode, "write").unwrap();
    d.press(KeyCode::Enter).wait().sees("Question 2 of 3");
    std::fs::remove_file(mode).unwrap();
}

#[test]
fn a_topic_prepared_before_there_were_lies_gets_them_when_it_is_opened() {
    let store = fresh_store();
    compacted(&store, &[]).app.shut_down();
    let history = History::new(store.sessions());
    let session = history.list().remove(0);
    // As it was saved then: without any lies in it.
    let file = store.sessions().join(format!("{}.json", session.id));
    let text = std::fs::read_to_string(&file).unwrap();
    let mut saved: serde_json::Value = serde_json::from_str(&text).unwrap();
    let bank = saved["bank"].as_object_mut().unwrap();
    bank.remove("summary_lies").unwrap();
    bank.remove("lesson_lies").unwrap();
    std::fs::write(&file, saved.to_string()).unwrap();

    let mut d = open(&store, &[]);
    d.press(KeyCode::F(3)).press(KeyCode::Enter);
    d.press(KeyCode::Char('1'))
        .sees("Jack in")
        .press(KeyCode::Esc);
    d.wait().press(KeyCode::Char('5')).sees("Jack in");
    assert!(history.list()[0].bank.is_full());
}
