use std::fs;

use super::live_terminal::LiveTerminal;
use crate::support::{MadeUpHome, is_there};

const PURGE: &str = "\"$DEEPWASH\" purge";

#[test]
fn a_terminal_opens_the_interface_and_q_gives_it_back() {
    let home = MadeUpHome::new();
    let target = home.create_project("app");
    let Some(mut terminal) = LiveTerminal::open(&home, PURGE) else {
        return;
    };
    let screen = terminal.wait_for("1 item selected");
    assert!(screen.contains("› 3 Purge"), "{screen}");
    terminal.type_text("q");
    let ended = terminal.end();
    assert_eq!(ended.code, 0, "{}", ended.text);
    ended.read_what_follows_the_screen();
    assert!(is_there(&target));
    assert!(!is_there(&home.locate_dirs().state));
}

#[test]
fn a_folder_goes_only_after_the_review_and_the_confirmation() {
    let home = MadeUpHome::new();
    let target = home.create_project("app");
    let recent = home.create_project_of("fresh", 0, 100);
    let Some(mut terminal) = LiveTerminal::open(&home, PURGE) else {
        return;
    };
    terminal.read_then_type("1 item selected", "\r");
    terminal.read_then_type("Will be removed permanently", "\r");
    assert!(is_there(&target));
    terminal.read_then_type("Press Enter or y to remove", "\r");
    let screen = terminal.wait_for("Removed 1 item");
    assert!(screen.contains("› result"), "{screen}");
    assert!(!is_there(&target) && is_there(&recent));
    terminal.type_text("q");
    let ended = terminal.end();
    assert_eq!(ended.code, 0, "{}", ended.text);
    assert!(
        ended
            .read_what_follows_the_screen()
            .contains("Removed 1 item")
    );
    let history = home.run(&["history"]);
    assert_eq!(history.results.matches("removed 1 item").count(), 1);
}

#[test]
fn keys_typed_ahead_remove_nothing() {
    let home = MadeUpHome::new();
    let target = home.create_project("app");
    let Some(mut terminal) = LiveTerminal::open(&home, PURGE) else {
        return;
    };
    terminal.type_text("\r\r\ry");
    terminal.wait_for("1 item selected");
    terminal.type_text("\r\r\ry\r\ryy");
    terminal.wait_for("Will be removed permanently");
    terminal.type_text("\u{3}");
    let ended = terminal.end();
    assert_eq!(ended.code, 130, "{}", ended.text);
    ended.read_what_follows_the_screen();
    assert!(is_there(&target));
}

#[test]
fn a_kept_folder_is_in_the_config_and_no_longer_offered() {
    let home = MadeUpHome::new();
    let target = home.create_project("app");
    let Some(mut terminal) = LiveTerminal::open(&home, PURGE) else {
        return;
    };
    terminal.wait_for("1 item selected");
    terminal.type_text("K");
    terminal.wait_for("is in the keep list now");
    terminal.wait_for("0 items selected");
    terminal.type_text("r");
    terminal.wait_for("not available");
    terminal.type_text("q");
    assert_eq!(terminal.end().code, 0);
    let (_, document) = home.run_json(&["purge"]);
    assert_eq!(document["totals"]["ticked"], 0, "{document}");
    assert!(is_there(&target));
}

#[test]
fn leaving_right_after_a_keep_still_writes_it() {
    let home = MadeUpHome::new();
    home.create_project("app");
    let Some(mut terminal) = LiveTerminal::open(&home, PURGE) else {
        return;
    };
    terminal.wait_for("1 item selected");
    terminal.type_text("Kq");
    assert_eq!(terminal.end().code, 0);
    let config = home.locate_dirs().config.join("config.toml");
    let config = fs::read_to_string(config).unwrap_or_default();
    assert!(config.contains("target"), "{config}");
}

#[test]
fn a_journal_that_cannot_be_written_asks_a_second_time() {
    let home = MadeUpHome::new();
    let target = home.create_project("app");
    let journal = home.locate_dirs().state.join("journal.jsonl");
    fs::create_dir_all(journal).unwrap();
    let Some(mut terminal) = LiveTerminal::open(&home, PURGE) else {
        return;
    };
    terminal.read_then_type("1 item selected", "\r");
    terminal.read_then_type("Will be removed permanently", "\r");
    terminal.read_then_type("Press Enter or y to remove", "\r");
    terminal.wait_for("will not be written down");
    assert!(is_there(&target));
    terminal.read_then_type("will not be written down", "\r");
    terminal.wait_for("Removed 1 item");
    assert!(!is_there(&target));
    terminal.type_text("q");
    assert_eq!(terminal.end().code, 0);
}

#[test]
fn an_item_named_by_an_option_is_ticked_and_its_removal_does_not_break_the_next_scan() {
    let home = MadeUpHome::new();
    let old = home.create_project("app");
    let recent = home.create_project_of("fresh", 0, 100);
    let kept = home.create_project("other");
    let command = format!(
        "{PURGE} --select '{}' --exclude '{}'",
        home.identify(&recent),
        home.identify(&kept)
    );
    let Some(mut terminal) = LiveTerminal::open(&home, &command) else {
        return;
    };
    terminal.read_then_type("2 items selected", "\r");
    terminal.read_then_type("Will be removed permanently", "\r");
    terminal.read_then_type("Press Enter or y to remove", "\r");
    terminal.read_then_type("Removed 2 items", "\r");
    let screen = terminal.wait_for("0 items selected");
    assert!(screen.contains("stays"), "{screen}");
    assert!(!is_there(&old) && !is_there(&recent) && is_there(&kept));
    terminal.type_text("q");
    assert_eq!(terminal.end().code, 0);
}
