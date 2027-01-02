use deepwash_core::model::{Method, Size, Target, Tool};
use ratatui::crossterm::event::KeyCode;

use super::installers::list_installers;
use super::overviewing::{find_line, stop_docker, tell_last_time};
use super::person::Person;
use super::plans::{build_folder, finish, list_folders};
use crate::exit::Failure;
use crate::tui::message::{Message, Screen};
use crate::tui::overview::DiskNews;

const SIZES: [(u16, u16); 7] = [
    (140, 40),
    (100, 30),
    (90, 16),
    (70, 24),
    (70, 16),
    (60, 18),
    (60, 16),
];
const NAMES: [&str; 4] = ["Clean", "Docker", "Purge", "Installer"];

fn read_disk(free_space: Option<u64>, total_space: Option<u64>) -> Person {
    let mut person = Person::open(Screen::Overview);
    person.app.update(Message::DiskRead(DiskNews {
        free_space,
        total_space,
        last_totals: Vec::new(),
    }));
    person
}

fn finish_with(person: &mut Person, tool: Tool, size: Size) {
    person.finish_scan(tool, vec![build_folder("app", "target", "x", size, 41)]);
}

fn read_panel(person: &Person) -> Vec<String> {
    let hidden = if person.app.size.0 >= 90 { 25 } else { 0 };
    let screen = person.look();
    let lines = screen.lines();
    lines
        .map(|line| line.chars().skip(hidden).collect())
        .collect()
}

fn assert_every_tool_is_there(person: &Person) {
    let panel = read_panel(person);
    for name in NAMES {
        let is_row = |line: &&String| {
            let line = line.trim_start_matches(['›', ' ']);
            line.starts_with(&format!("{name} ")) && !line.starts_with(&format!("{name} !"))
        };
        let rows = panel.iter().skip(2).filter(is_row).count();
        assert_eq!(rows, 1, "{name}\n{}", person.look());
    }
}

#[test]
fn the_gauge_says_used_and_free() {
    let person = read_disk(Some(118_000_000_000), Some(500_000_000_000));
    let line = find_line(&person, "76 % used, 118 GB free");
    assert!(line.contains("Disk") && line.contains("█") && line.contains("░"));
    let nearly_full = read_disk(Some(1), Some(500_000_000_000));
    find_line(&nearly_full, "99 % used, 1 B free");
}

#[test]
fn an_unknown_disk_size_shows_free_space_only() {
    for total in [None, Some(0), Some(5)] {
        let person = read_disk(Some(118_000_000_000), total);
        let line = find_line(&person, "118 GB free");
        assert!(!line.contains(['%', '█', '░']), "{line}");
    }
    let person = read_disk(None, Some(500_000_000_000));
    assert!(find_line(&person, "Disk").contains("not known"));
}

#[test]
fn the_total_keeps_the_weakest_certainty() {
    let read = |sizes: [Size; 3]| {
        let mut person = Person::open(Screen::Overview);
        finish_with(&mut person, Tool::Clean, sizes[0]);
        finish_with(&mut person, Tool::Docker, sizes[1]);
        finish_with(&mut person, Tool::Purge, sizes[2]);
        person.finish_scan(Tool::Installer, Vec::new());
        find_line(&person, "Total")
    };
    let (one, two) = (Size::Exact(1_000_000_000), Size::Exact(2_000_000_000));
    let about = Size::Estimated(1_000_000_000);
    let exact = read([one, one, two]);
    assert!(
        exact.contains("  4 GB could be freed, 4 GB selected"),
        "{exact}"
    );
    let estimated = read([one, about, two]);
    assert!(
        estimated.contains("~4 GB could be freed, ~4 GB selected"),
        "{estimated}"
    );
    let partial = read([Size::AtLeast(1_000_000_000), about, two]);
    assert!(
        partial.contains("≥ 4 GB could be freed, ≥ 4 GB selected"),
        "{partial}"
    );
}

#[test]
fn the_total_is_a_lower_bound_until_every_tool_has_answered() {
    let mut person = Person::open(Screen::Overview);
    assert!(find_line(&person, "Total").contains("..."));
    for tool in [Tool::Clean, Tool::Purge] {
        finish_with(&mut person, tool, Size::Exact(1_000_000_000));
    }
    find_line(&person, "Total   ≥ 2 GB could be freed, 2 GB selected");
    person.finish_scan(Tool::Installer, Vec::new());
    stop_docker(&mut person);
    find_line(&person, "Total   ≥ 2 GB could be freed, 2 GB selected");
}

#[test]
fn installers_free_nothing_before_the_trash_is_emptied() {
    let mut person = Person::open(Screen::Overview);
    for tool in [Tool::Clean, Tool::Docker, Tool::Purge] {
        finish_with(&mut person, tool, Size::Exact(1_000_000_000));
    }
    person.finish_scan(Tool::Installer, list_installers());
    find_line(&person, "Total   3 GB could be freed");
    let row = find_line(&person, "to the Trash");
    assert!(row.contains("Installer") && row.contains("3.4 GB"), "{row}");
    find_line(&person, "frees its space only when the Trash is emptied");

    let mut for_good = list_installers();
    for item in &mut for_good {
        if let Target::Path { method, .. } = &mut item.target {
            *method = Method::Delete;
        }
    }
    person.type_key('r');
    for tool in [Tool::Clean, Tool::Docker, Tool::Purge] {
        finish_with(&mut person, tool, Size::Exact(1_000_000_000));
    }
    person.finish_scan(Tool::Installer, for_good);
    assert!(!person.look().contains("Trash"), "{}", person.look());
    find_line(&person, "Total   6.3 GB could be freed");
}

#[test]
fn the_overview_shows_four_tools_as_they_answer() {
    let mut person = Person::open(Screen::Overview);
    assert_eq!(person.look().matches("looking, 0 items").count(), 4);
    person.finish_scan(Tool::Purge, list_folders());
    assert_eq!(person.look().matches("looking, 0 items").count(), 3);
    find_line(&person, "3 of 6 items");
    assert_every_tool_is_there(&person);
}

#[test]
fn one_tool_that_fails_hides_no_other() {
    let mut person = Person::open(Screen::Overview);
    person.finish_every_scan();
    person.type_key('r');
    person.finish_every_scan();
    person.type_key('r');
    stop_docker(&mut person);
    for size in SIZES {
        person.resize(size.0, size.1);
        assert_every_tool_is_there(&person);
        assert!(person.look().contains("not running"), "{}", person.look());
    }
}

#[test]
fn last_known_totals_of_four_tools() {
    let mut person = Person::open(Screen::Overview);
    tell_last_time(&mut person);
    for size in SIZES {
        person.resize(size.0, size.1);
        let screen = person.look();
        assert_eq!(screen.matches("last time").count(), 4, "{screen}");
        for total in ["3.3 GB", "~7.1 GB", "≥ 5.1 GB", "640 MB"] {
            assert!(screen.contains(total), "{total}\n{screen}");
        }
        assert!(!screen.contains("GB could be freed"), "{screen}");
    }
}

#[test]
fn every_tool_and_the_pointed_one_are_in_sight_at_every_size() {
    let fill: [fn(&mut Person); 3] = [
        Person::finish_every_scan,
        Person::finish_every_scan_with_a_warning,
        Person::fail_every_scan,
    ];
    for fill in fill {
        let mut person = Person::open(Screen::Overview);
        fill(&mut person);
        for size in SIZES {
            person.resize(size.0, size.1);
            person.press(KeyCode::Home);
            for name in NAMES {
                assert_every_tool_is_there(&person);
                find_line(&person, &format!("› {name} "));
                find_line(&person, "Nothing is removed before you");
                person.press(KeyCode::Down);
            }
        }
    }
}

#[test]
fn the_table_stays_where_it_is_while_the_cursor_moves() {
    let mut person = Person::open(Screen::Overview);
    person.finish_every_scan_with_a_warning();
    for size in SIZES {
        person.resize(size.0, size.1);
        person.press(KeyCode::Home);
        let find = |person: &Person| {
            let panel = read_panel(person);
            panel.iter().position(|line| line.contains("of 6 items"))
        };
        let first = find(&person);
        person.press(KeyCode::End);
        assert_eq!(find(&person), first);
    }
}

#[test]
fn installers_that_are_still_looked_for_leave_the_total_whole() {
    let mut person = Person::open(Screen::Overview);
    for tool in [Tool::Clean, Tool::Docker] {
        finish_with(&mut person, tool, Size::Exact(1_000_000));
    }
    assert!(find_line(&person, "Total").contains("≥ 2 MB could be freed"));
    finish_with(&mut person, Tool::Purge, Size::Exact(1_000_000));
    assert!(find_line(&person, "Total").contains(" 3 MB could be freed"));
    assert!(!find_line(&person, "Total").contains('≥'));
}

#[test]
fn a_total_of_nothing_is_said_in_words() {
    let mut person = Person::open(Screen::Overview);
    for tool in [Tool::Clean, Tool::Purge, Tool::Installer] {
        person.finish_scan(tool, Vec::new());
    }
    assert!(find_line(&person, "Total").contains("..."));
    stop_docker(&mut person);
    let line = find_line(&person, "Total");
    assert!(
        line.contains("nothing that could be freed was found"),
        "{line}"
    );
}

#[test]
fn a_total_that_nobody_knows_is_never_called_nothing() {
    let open = || {
        let mut person = Person::open(Screen::Overview);
        person.finish_scan(Tool::Docker, Vec::new());
        person.finish_scan(Tool::Installer, Vec::new());
        person
    };
    let mut refused = open();
    for tool in [Tool::Clean, Tool::Purge] {
        let failure = Failure::refused("run it without sudo").say_in_short("not with sudo");
        refused.app.update(Message::ScanDone(tool, Err(failure)));
    }
    let expected = "not known (Clean: not with sudo, Purge: not with sudo)";
    let line = find_line(&refused, "Total");
    assert!(line.contains(expected), "{line}");
    let mut unusable = open();
    for tool in [Tool::Clean, Tool::Purge] {
        let mut scanned = finish(Vec::new(), Vec::new());
        scanned.findings.why_nothing_may_go = Some("the settings cannot be used");
        unusable.app.update(Message::ScanDone(tool, Ok(scanned)));
    }
    let line = find_line(&unusable, "Total");
    assert!(
        line.contains("not known (the settings cannot be used)"),
        "{line}"
    );
    let mut unread = open();
    unread.finish_scan(Tool::Clean, Vec::new());
    let mut scanned = finish(Vec::new(), Vec::new());
    scanned.could_be_freed.size = Size::AtLeast(0);
    unread
        .app
        .update(Message::ScanDone(Tool::Purge, Ok(scanned)));
    let line = find_line(&unread, "Total");
    assert!(
        line.contains("not known (Purge: not everything could be measured)"),
        "{line}"
    );
}
