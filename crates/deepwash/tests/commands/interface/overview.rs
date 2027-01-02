use std::time::{Duration, Instant};

use deepwash_fake_engine::{FakeEngine, Reply, STOPPED, Stock};

use super::last_totals::wait_for_totals;
use super::live_terminal::{Ended, LiveTerminal, Settings};
use crate::support::{MadeUpHome, is_there};

pub const DEEPWASH: &str = "\"$DEEPWASH\"";
pub const AT_ONCE: Duration = Duration::from_secs(5);

pub fn open(home: &MadeUpHome, engine: &str, command: &str) -> Option<LiveTerminal> {
    let settings = Settings {
        variables: &[("DOCKER_HOST", engine)],
        ..Settings::default()
    };
    LiveTerminal::open_with(home, command, &settings)
}

pub fn open_to_remove_from(home: &MadeUpHome, engine: &str, command: &str) -> Option<LiveTerminal> {
    let settings = Settings {
        variables: &[("DOCKER_HOST", engine)],
        is_for_an_engine: true,
        ..Settings::default()
    };
    LiveTerminal::open_with(home, command, &settings)
}

pub fn quit(mut terminal: LiveTerminal) -> Ended {
    terminal.type_text("q");
    let ended = terminal.end();
    assert_eq!(ended.code, 0, "{}", ended.text);
    ended.read_what_follows_the_screen();
    ended
}

pub fn hang() -> FakeEngine {
    let engine = Stock::usual().serve();
    engine.reply("/system/df", Reply::Never);
    engine
}

#[test]
fn deepwash_alone_opens_the_overview_and_changes_nothing() {
    let (home, engine) = (MadeUpHome::new(), Stock::usual().serve());
    let target = home.create_project("app");
    let Some(terminal) = open(&home, &engine.host, DEEPWASH) else {
        return;
    };
    terminal.wait_for("7 items");
    let screen = terminal.wait_for("1 item");
    assert!(screen.contains("› 1 Overview"), "{screen}");
    let totals = wait_for_totals(&home, "purge");
    assert!(!totals.contains("app") && !totals.contains("shop"));
    quit(terminal);
    assert!(is_there(&target) && !is_there(&home.locate_dirs().state));
    assert_eq!(engine.list_changes(), [""; 0]);
}

#[test]
fn docker_down_does_not_hide_purge() {
    let home = MadeUpHome::new();
    home.create_project("app");
    let Some(terminal) = open(&home, "", DEEPWASH) else {
        return;
    };
    terminal.wait_for("Docker    not running");
    terminal.wait_for("1 item");
    quit(terminal);
}

#[test]
fn full_flow_in_pseudo_terminal() {
    let (home, engine) = (MadeUpHome::new(), hang());
    let target = home.create_project("app");
    let recent = home.create_project_of("fresh", 0, 100);
    let Some(mut terminal) = open(&home, &engine.host, DEEPWASH) else {
        return;
    };
    terminal.wait_for("2 items");
    terminal.type_text("jj\r");
    terminal.wait_for("1 item selected");
    terminal.type_text(" ");
    terminal.wait_for("0 items selected");
    terminal.type_text("j ");
    terminal.read_then_type("1 item selected", "\r");
    terminal.read_then_type("Will be removed permanently", "\r");
    assert!(is_there(&target) && is_there(&recent));
    terminal.read_then_type("Press Enter or y to remove", "\r");
    terminal.wait_for("Removed 1 item");
    assert!(is_there(&target) && !is_there(&recent));
    terminal.read_then_type("Removed 1 item", "\r");
    terminal.wait_for("selected, ");
    terminal.type_text("6");
    terminal.wait_for("removed 1 item, ");
    terminal.type_text("\r");
    terminal.wait_for("removed  ");
    quit(terminal);
    let (_, history) = home.run_json(&["history"]);
    assert_eq!(history["runs"].as_array().unwrap().len(), 1);
    assert_eq!(engine.list_changes(), [""; 0]);
}

#[test]
fn ctrl_c_once_stops_after_current_item() {
    let (home, engine) = (MadeUpHome::new(), Stock::usual().serve());
    let slow = Reply::Late(Duration::from_secs(2), Box::new(Reply::Nothing(204)));
    engine.reply(&format!("DELETE /containers/{STOPPED}"), slow);
    let Some(mut terminal) = open_to_remove_from(&home, &engine.host, DEEPWASH) else {
        return;
    };
    terminal.wait_for("7 items");
    terminal.type_text("j\r");
    terminal.read_then_type("3 items selected", "\r");
    terminal.read_then_type("Will be removed permanently", "\r");
    terminal.read_then_type("Press Enter or y to remove", "\r");
    terminal.wait_for("Removing shop-web-1");
    terminal.type_text("\u{3}");
    terminal.wait_for("Removed 1 item");
    terminal.wait_for("Cancelled: the items that had not started");
    assert_eq!(engine.list_changes().len(), 1);
    terminal.type_text("q");
    assert_eq!(terminal.end().code, 130);
}

#[test]
fn leaving_while_the_tools_are_scanned_ends_at_once() {
    for (key, code) in [("q", 0), ("\u{3}", 130)] {
        let (home, engine) = (MadeUpHome::new(), hang());
        let Some(mut terminal) = open(&home, &engine.host, DEEPWASH) else {
            return;
        };
        terminal.wait_for("looking");
        let started = Instant::now();
        terminal.type_text(key);
        let ended = terminal.end();
        assert!(started.elapsed() < AT_ONCE);
        assert_eq!(ended.code, code, "{}", ended.text);
        ended.read_what_follows_the_screen();
        assert!(!is_there(&home.locate_dirs().state));
    }
}

#[test]
fn details_are_written_only_after_the_screen_was_left() {
    let (home, engine) = (MadeUpHome::new(), Stock::usual().serve());
    let Some(mut terminal) = open(&home, &engine.host, "\"$DEEPWASH\" --debug") else {
        return;
    };
    terminal.wait_for("7 items");
    terminal.type_text("jj");
    assert!(!terminal.wait_for("› Purge").contains("debug: "));
    let ended = quit(terminal);
    let details = ended.read_what_follows_the_screen();
    for expected in [
        "first frame drawn after",
        "docker: scan ended",
        "from a key",
    ] {
        assert!(details.contains(expected), "{expected}: {details}");
    }
    let (screen, _) = ended.text.split_once("debug: ").unwrap();
    assert!(screen.contains("\u{1b}[?1049l"));
}
