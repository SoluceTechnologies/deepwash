use std::time::Duration;

use deepwash_core::model::{ScanEvent, Size, Tool};
use deepwash_core::scan::LastTotals;
use ratatui::crossterm::event::KeyCode;
use ratatui::style::Color;

use super::objects::{build_engine, list_objects};
use super::person::{Person, choose_theme};
use super::plans::{ONE_DAY, finish, list_folders, tell_opening};
use crate::exit::{Exit, Failure};
use crate::tui::message::{Effect, Message, Screen, Stage};
use crate::tui::overview::DiskNews;

pub fn tell_last_time(person: &mut Person) {
    let total = |tool, size, days| LastTotals {
        tool,
        size,
        at: tell_opening() - ONE_DAY * days,
    };
    person.app.update(Message::DiskRead(DiskNews {
        free_space: Some(118_000_000_000),
        last_totals: vec![
            total(Tool::Clean, Size::Exact(3_300_000_000), 1),
            total(Tool::Docker, Size::Estimated(7_100_000_000), 3),
            total(Tool::Purge, Size::AtLeast(5_100_000_000), 0),
            total(Tool::Installer, Size::Exact(640_000_000), 2),
        ],
    }));
}

pub fn stop_docker(person: &mut Person) {
    let failure = Failure::new(
        Exit::Unavailable,
        "no container engine was found. Start Docker or Podman, or give its address with 'deepwash docker --host ADDRESS'. Deepwash never starts an engine: start Docker with 'sudo systemctl start docker', or Podman with 'systemctl --user start podman.socket'",
    );
    let failure = failure.say_in_short("not running");
    person
        .app
        .update(Message::ScanDone(Tool::Docker, Err(failure)));
}

fn find_line(person: &Person, wanted: &str) -> String {
    let screen = person.look();
    let line = screen.lines().find(|line| line.contains(wanted));
    line.unwrap_or_else(|| panic!("no '{wanted}' in\n{screen}"))
        .into()
}

#[test]
fn the_overview_scans_every_tool_at_once_and_only_once() {
    let mut person = Person::open(Screen::Purge);
    let effects = person.type_key('1');
    assert!(matches!(
        effects[..],
        [
            Effect::StartScan(Tool::Clean),
            Effect::StartScan(Tool::Docker),
            Effect::StartScan(Tool::Installer),
            Effect::ReadDisk
        ]
    ));
    assert!(matches!(person.type_key('r')[..], [Effect::ReadDisk]));
    person.finish_scan(Tool::Purge, list_folders());
    assert!(matches!(
        person.type_key('r')[..],
        [Effect::StartScan(Tool::Purge), Effect::ReadDisk]
    ));
    person.finish_every_scan();
    assert!(person.type_key('2').is_empty());
    assert!(matches!(person.type_key('1')[..], [Effect::ReadDisk]));
}

#[test]
fn overview_shows_last_known_then_replaces_it() {
    let mut person = Person::open(Screen::Overview);
    assert!(!person.look().contains("last time"));
    tell_last_time(&mut person);
    let old = find_line(&person, "~7.1 GB");
    assert!(
        old.contains("last time") && old.contains("3 days ago"),
        "{old}"
    );
    assert!(find_line(&person, "≥ 5.1 GB").contains("today"));
    person.finish_scan(Tool::Docker, list_objects());
    let screen = person.look();
    assert!(!screen.contains("7.1 GB"), "{screen}");
    assert_eq!(screen.matches("last time").count(), 3, "{screen}");
    let list = person.app.list_of(Tool::Docker);
    assert_eq!(list.could_be_freed.items, 5);
    assert!(find_line(&person, "could be freed  ").contains("5 items"));
    let old_news = DiskNews {
        free_space: None,
        last_totals: vec![LastTotals {
            tool: Tool::Docker,
            size: Size::Exact(1),
            at: tell_opening(),
        }],
    };
    person.app.update(Message::DiskRead(old_news));
    person.type_key('r');
    let last = find_line(&person, "~2.4 GB");
    assert!(
        last.contains("last time") && last.contains("today") && !last.contains(" 1 B"),
        "{last}"
    );
}

#[test]
fn cached_totals_never_create_items() {
    let mut person = Person::open(Screen::Overview);
    tell_last_time(&mut person);
    for key in ['2', '3', '4', '5'] {
        person.type_key(key);
        assert!(person.list().findings.plan.items.is_empty());
        assert_eq!(person.list().ticks.count(), 0);
        person.press(KeyCode::Enter);
        assert_eq!(person.app.stage, Stage::List);
    }
}

#[test]
fn docker_down_does_not_hide_purge() {
    let mut person = Person::open(Screen::Overview);
    stop_docker(&mut person);
    person.finish_scan(Tool::Purge, list_folders());
    let screen = person.look();
    assert!(screen.contains("Docker: not running"), "{screen}");
    assert!(find_line(&person, "selected  ").contains("3 items"));
    assert_eq!(person.app.conclude(), Exit::Success);
}

#[test]
fn enter_opens_the_tool_at_the_cursor_and_nothing_else() {
    let mut person = Person::open(Screen::Overview);
    person.finish_every_scan();
    for key in [' ', 'a', 'K', 'y'] {
        let docker = person.app.list_of(Tool::Docker).ticks.count();
        assert!(person.type_key(key).is_empty());
        assert_eq!(person.app.list_of(Tool::Docker).ticks.count(), docker);
        assert_eq!(person.app.stage, Stage::List);
    }
    person.press(KeyCode::Down);
    person.press(KeyCode::Down);
    assert!(person.press(KeyCode::Enter).is_empty());
    assert_eq!(
        (person.app.screen, person.app.stage),
        (Screen::Purge, Stage::List)
    );
    person.press(KeyCode::Esc);
    assert_eq!(person.app.screen, Screen::Overview);
    person.press(KeyCode::Up);
    person.press(KeyCode::Right);
    assert_eq!(person.app.screen, Screen::Docker);
}

#[test]
fn esc_goes_home_only_when_the_overview_was_opened_first() {
    let mut person = Person::see_folders();
    assert!(person.press(KeyCode::Esc).is_empty());
    assert_eq!(person.app.screen, Screen::Purge);
}

#[test]
fn a_click_opens_the_tool_that_was_drawn_there() {
    for (width, height) in [(140, 40), (100, 30), (70, 24), (60, 16)] {
        for (name, screen) in [
            ("could be freed", Screen::Clean),
            ("Clean", Screen::Clean),
            ("Docker", Screen::Docker),
            ("Purge", Screen::Purge),
        ] {
            let mut person = Person::open(Screen::Overview);
            person.finish_every_scan();
            person.resize(width, height);
            let drawn = person.look();
            let panel = if width >= 90 { 25 } else { 0 };
            let rows = drawn.lines().map(|line| line.chars().skip(panel).collect());
            let rows: Vec<String> = rows.collect();
            let is_tool = |row: &String| row.trim_start_matches(['›', ' ']).starts_with(name);
            let row = rows.iter().skip(2).position(is_tool);
            let row = u16::try_from(row.unwrap() + 2).unwrap();
            person.click(width - 5, row);
            assert_eq!(person.app.screen, screen, "{name}\n{drawn}");
        }
    }
}

#[test]
fn a_remote_engine_is_red_on_the_overview() {
    let mut person = Person::open(Screen::Docker);
    let scanned = finish(list_objects(), vec![build_engine(false)]);
    person
        .app
        .update(Message::ScanDone(Tool::Docker, Ok(scanned)));
    person.type_key('1');
    let screen = person.look();
    assert!(
        screen.contains("REMOTE Docker engine 'production'"),
        "{screen}"
    );
    let cells = person.draw().content;
    let is_red = |cell: &ratatui::buffer::Cell| {
        cell.symbol() == "R" && cell.fg == Color::Rgb(0xe1, 0x2a, 0x30)
    };
    assert!(cells.iter().any(is_red));
}

#[test]
fn what_a_scan_has_found_so_far_is_counted_while_it_runs() {
    let mut person = Person::open(Screen::Overview);
    for item in list_folders() {
        person
            .app
            .update(Message::Scan(Tool::Purge, ScanEvent::Item(item)));
    }
    person.wait(Duration::from_millis(200));
    assert!(find_line(&person, "7 items").contains("looking"));
    assert!(find_line(&person, "0 items").contains("looking"));
}

#[test]
fn a_warning_of_a_tool_is_not_lost_on_the_overview() {
    let mut person = Person::open(Screen::Overview);
    let mut scanned = finish(list_folders(), Vec::new());
    scanned.findings.warnings = vec!["nothing can be removed for now: the config is broken".into()];
    person
        .app
        .update(Message::ScanDone(Tool::Purge, Ok(scanned)));
    find_line(&person, "! 1 message, m to read: nothing can be removed");
}

#[test]
fn a_new_person_reads_what_protects_them_and_the_sidebar_gives_amounts() {
    let mut person = Person::open(Screen::Overview);
    person.finish_every_scan();
    for (width, height) in [(140, 40), (100, 30), (70, 24), (60, 16)] {
        person.resize(width, height);
        find_line(
            &person,
            "Nothing is removed before you review and confirm it.",
        );
    }
    person.resize(100, 30);
    find_line(&person, "3 Docker      ~1.8 GB │");
    find_line(&person, "4 Purge      ≥ 2.2 GB │");
}

#[test]
fn a_long_total_never_touches_the_name_in_the_sidebar() {
    let in_ascii = || {
        choose_theme(|clues| {
            clues.is_colour_refused = true;
            clues.character_set = "C".into();
        })
    };
    let sizes = [(99_900_000_000, "99.9 GB"), (999_000_000_000, "999 GB")];
    for (bytes, written) in sizes {
        for theme in [choose_theme(|_| {}), in_ascii()] {
            let mut person = Person::open_with(Screen::Overview, theme);
            let mut items = list_objects();
            items.truncate(2);
            items[1].size = Size::AtLeast(bytes);
            person.finish_scan(Tool::Docker, items);
            let screen = person.look();
            let line = screen.lines().find(|line| line.contains("3 Docker"));
            let side: String = line.unwrap().chars().take(24).collect();
            assert!(side.contains("3 Docker ") && !side.contains('['), "{side}");
            assert!(side.trim_end().ends_with(written), "{side}");
        }
    }
}

#[test]
fn a_total_that_is_not_known_is_never_shown_as_last_time() {
    let mut person = Person::open(Screen::Overview);
    let mut scanned = finish(Vec::new(), Vec::new());
    scanned.could_be_freed.size = Size::AtLeast(0);
    person
        .app
        .update(Message::ScanDone(Tool::Purge, Ok(scanned)));
    assert!(find_line(&person, "could be freed  ").contains("unknown size"));
    person.type_key('r');
    assert!(!person.look().contains("last time"), "{}", person.look());
}
