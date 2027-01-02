use std::fs;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use deepwash_fake_engine::{Reply, STOPPED, Stock};

use super::overview::{AT_ONCE, DEEPWASH, hang, open, open_to_remove_from, quit};
use crate::support::{MadeUpHome, is_there};

fn locate_totals(home: &MadeUpHome) -> PathBuf {
    home.locate_dirs().cache.join("last_totals.json")
}

pub fn wait_for_totals(home: &MadeUpHome, wanted: &str) -> String {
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
    assert!(screen.contains("~2") && screen.contains("today"));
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
            terminal.wait_for("selected, ");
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
fn a_removal_drops_the_last_total_of_its_tool_only() {
    let (home, engine) = (MadeUpHome::new(), Stock::usual().serve());
    home.create_project("app");
    let Some(mut terminal) = open(&home, &engine.host, DEEPWASH) else {
        return;
    };
    wait_for_totals(&home, "purge");
    wait_for_totals(&home, "docker");
    terminal.type_text("4");
    terminal.read_then_type("1 item selected", "\r");
    terminal.read_then_type("Will be removed permanently", "\r");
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
    let Some(mut terminal) = open_to_remove_from(&home, &engine.host, DEEPWASH) else {
        return;
    };
    wait_for_totals(&home, "purge");
    wait_for_totals(&home, "docker");
    terminal.type_text("3");
    terminal.read_then_type("3 items selected", "\r");
    terminal.read_then_type("Will be removed permanently", "\r");
    terminal.read_then_type("Press Enter or y to remove", "\r");
    terminal.wait_for("Removing shop-web-1");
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
    terminal.type_text("4");
    terminal.wait_for("[-]");
    terminal.type_text("1");
    terminal.wait_for("Free space");
    quit(terminal);
    assert!(!is_there(&locate_totals(&home)));
}

#[test]
fn a_removal_in_the_interface_of_one_tool_drops_its_total_too() {
    let home = MadeUpHome::new();
    home.create_project("app");
    let Some(terminal) = open(&home, "", DEEPWASH) else {
        return;
    };
    wait_for_totals(&home, "purge");
    quit(terminal);
    let Some(mut terminal) = open(&home, "", "\"$DEEPWASH\" purge") else {
        return;
    };
    terminal.read_then_type("1 item selected", "\r");
    terminal.read_then_type("Will be removed permanently", "\r");
    assert!(
        fs::read_to_string(locate_totals(&home))
            .unwrap()
            .contains("purge")
    );
    terminal.read_then_type("Press Enter or y to remove", "\r");
    terminal.wait_for("Removed 1 item");
    quit(terminal);
    let totals = fs::read_to_string(locate_totals(&home)).unwrap();
    assert!(!totals.contains("purge"), "{totals}");
}
