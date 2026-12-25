use std::fs;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use deepwash_fake_engine::{FakeEngine, Reply, STOPPED, Stock};

use super::live_terminal::{Ended, LiveTerminal, Settings};
use crate::support::{MadeUpHome, is_there};

const DEEPWASH: &str = "\"$DEEPWASH\"";
const AT_ONCE: Duration = Duration::from_secs(5);

fn open(home: &MadeUpHome, engine: &str, command: &str) -> Option<LiveTerminal> {
    let settings = Settings {
        variables: &[("DOCKER_HOST", engine)],
        is_in_sandbox: false,
        ..Settings::default()
    };
    LiveTerminal::open_with(home, command, &settings)
}

fn quit(mut terminal: LiveTerminal) -> Ended {
    terminal.type_text("q");
    let ended = terminal.end();
    assert_eq!(ended.code, 0, "{}", ended.text);
    ended.read_what_follows_the_screen();
    ended
}

fn locate_totals(home: &MadeUpHome) -> PathBuf {
    home.locate_dirs().cache.join("last_totals.json")
}

fn wait_for_totals(home: &MadeUpHome, wanted: &str) -> String {
    let started = Instant::now();
    loop {
        let totals = fs::read_to_string(locate_totals(home)).unwrap_or_default();
        if totals.contains(wanted) {
            return totals;
        }
        assert!(started.elapsed() < AT_ONCE, "no '{wanted}' in {totals}");
        std::thread::sleep(Duration::from_millis(10));
    }
}

fn hang() -> FakeEngine {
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
fn the_last_total_is_shown_until_the_new_one_is_there() {
    let (home, engine) = (MadeUpHome::new(), Stock::usual().serve());
    let Some(terminal) = open(&home, &engine.host, DEEPWASH) else {
        return;
    };
    wait_for_totals(&home, "docker");
    quit(terminal);
    let slow = hang();
    let Some(terminal) = open(&home, &slow.host, DEEPWASH) else {
        return;
    };
    let screen = terminal.wait_for("last time");
    assert!(screen.contains("estimated 2") && screen.contains("today"));
    quit(terminal);
}

#[test]
fn an_unusable_cache_changes_nothing_for_the_person() {
    for damage in ["folder", "text", "file at the place of the folder"] {
        let home = MadeUpHome::new();
        home.create_project("app");
        let file = locate_totals(&home);
        let folder = file.parent().unwrap();
        match damage {
            "folder" => fs::create_dir_all(&file).unwrap(),
            "text" => {
                fs::create_dir_all(folder).unwrap();
                fs::write(&file, "{\"version\":1,\"totals\":[{\u{1b}").unwrap();
            }
            _ => {
                fs::create_dir_all(folder.parent().unwrap()).unwrap();
                fs::write(folder, "precious").unwrap();
            }
        }
        let Some(terminal) = open(&home, "", DEEPWASH) else {
            return;
        };
        let screen = terminal.wait_for("1 item");
        assert!(!screen.contains("last time"), "{screen}");
        assert!(!screen.contains("last_totals"), "{screen}");
        quit(terminal);
    }
}

#[test]
fn only_the_overview_writes_the_totals() {
    let (home, engine) = (MadeUpHome::new(), Stock::usual().serve());
    home.create_project("app");
    for command in [
        "\"$DEEPWASH\" purge",
        "\"$DEEPWASH\" docker",
        "\"$DEEPWASH\" purge --no-tui",
        "\"$DEEPWASH\" docker --no-tui",
        "\"$DEEPWASH\" --no-tui",
        "\"$DEEPWASH\" --json",
    ] {
        let Some(mut terminal) = open(&home, &engine.host, command) else {
            return;
        };
        if !command.contains("--") {
            terminal.wait_for("ticked, ");
            terminal.type_text("1");
            terminal.wait_for("Free space on the disk");
            terminal.wait_for("1 item");
            terminal.wait_for("7 items");
            terminal.type_text("q");
        }
        assert_eq!(terminal.end().code, 0);
        assert!(!is_there(&home.locate_dirs().cache), "{command}");
    }
}

#[test]
fn docker_down_does_not_hide_purge() {
    let home = MadeUpHome::new();
    home.create_project("app");
    let Some(terminal) = open(&home, "", DEEPWASH) else {
        return;
    };
    terminal.wait_for("Docker: not running");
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
    terminal.type_text("j\r");
    terminal.wait_for("1 item ticked");
    terminal.type_text(" ");
    terminal.wait_for("0 items ticked");
    terminal.type_text("j ");
    terminal.read_then_type("1 item ticked", "\r");
    terminal.read_then_type("Goes for good", "\r");
    assert!(is_there(&target) && is_there(&recent));
    terminal.read_then_type("Press Enter or y to remove", "\r");
    terminal.wait_for("Removed 1 item");
    assert!(is_there(&target) && !is_there(&recent));
    terminal.read_then_type("Removed 1 item", "\r");
    terminal.wait_for("ticked, ");
    terminal.type_text("4");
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
    let Some(mut terminal) = open(&home, &engine.host, DEEPWASH) else {
        return;
    };
    terminal.wait_for("7 items");
    terminal.type_text("\r");
    terminal.read_then_type("3 items ticked", "\r");
    terminal.read_then_type("Goes for good", "\r");
    terminal.read_then_type("Press Enter or y to remove", "\r");
    terminal.wait_for("Now: shop-web-1");
    terminal.type_text("\u{3}");
    terminal.wait_for("Removed 1 item");
    terminal.wait_for("Cancelled: the items that had not started");
    assert_eq!(engine.list_changes().len(), 1);
    terminal.type_text("q");
    assert_eq!(terminal.end().code, 130);
}

#[test]
fn leaving_while_both_tools_are_scanned_ends_at_once() {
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
    terminal.type_text("j");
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

#[test]
fn a_removal_drops_the_last_total_of_its_tool_only() {
    let (home, engine) = (MadeUpHome::new(), Stock::usual().serve());
    home.create_project("app");
    let Some(mut terminal) = open(&home, &engine.host, DEEPWASH) else {
        return;
    };
    wait_for_totals(&home, "purge");
    wait_for_totals(&home, "docker");
    terminal.type_text("3");
    terminal.read_then_type("1 item ticked", "\r");
    terminal.read_then_type("Goes for good", "\r");
    terminal.read_then_type("Press Enter or y to remove", "\r");
    terminal.wait_for("Removed 1 item");
    quit(terminal);
    let totals = fs::read_to_string(locate_totals(&home)).unwrap();
    assert!(
        totals.contains("docker") && !totals.contains("purge"),
        "{totals}"
    );
}

#[test]
fn a_removal_that_is_left_at_once_drops_the_last_total_too() {
    let (home, engine) = (MadeUpHome::new(), Stock::usual().serve());
    engine.reply(&format!("DELETE /containers/{STOPPED}"), Reply::Never);
    let Some(mut terminal) = open(&home, &engine.host, DEEPWASH) else {
        return;
    };
    wait_for_totals(&home, "purge");
    wait_for_totals(&home, "docker");
    terminal.type_text("2");
    terminal.read_then_type("3 items ticked", "\r");
    terminal.read_then_type("Goes for good", "\r");
    terminal.read_then_type("Press Enter or y to remove", "\r");
    terminal.wait_for("Now: shop-web-1");
    terminal.type_text("\u{3}");
    terminal.wait_for("Ctrl-C leaves at once");
    terminal.type_text("\u{3}");
    assert_eq!(terminal.end().code, 130);
    let totals = fs::read_to_string(locate_totals(&home)).unwrap();
    assert!(
        totals.contains("purge") && !totals.contains("docker"),
        "{totals}"
    );
}

#[test]
fn unusable_settings_are_named_first_and_leave_no_total() {
    let home = MadeUpHome::new();
    home.create_project("app");
    home.write_config("keep = [");
    let Some(mut terminal) = open(&home, "", DEEPWASH) else {
        return;
    };
    let screen = terminal.wait_for("1 message, m to read: the settings cannot be used");
    assert!(screen.contains("0 items"), "{screen}");
    terminal.type_text("3");
    terminal.wait_for("[-]");
    terminal.type_text("1");
    terminal.wait_for("Free space");
    quit(terminal);
    assert!(!is_there(&locate_totals(&home)));
}
