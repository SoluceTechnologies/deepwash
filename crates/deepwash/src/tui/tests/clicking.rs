use std::time::Duration;

use deepwash_core::model::{Item, Size, Tool};
use ratatui::crossterm::event::{KeyCode, KeyModifiers, MouseEvent, MouseEventKind};

use super::person::Person;
use super::plans::build_folder;
use crate::tui::message::{Effect, Message, Screen, Stage};

fn find_line(person: &Person, wanted: &str) -> u16 {
    let screen = person.look();
    let line = screen.lines().position(|line| line.contains(wanted));
    u16::try_from(line.unwrap_or_else(|| panic!("{screen}"))).unwrap()
}

#[test]
fn a_click_on_a_row_ticks_it() {
    let mut person = Person::see_folders();
    let line = find_line(&person, ".venv");
    person.click(40, line);
    assert!(person.name_item_at_cursor().ends_with(".venv"));
    assert!(person.list_ticked().iter().any(|id| id.ends_with(".venv")));
    person.click(40, line);
    assert!(!person.list_ticked().iter().any(|id| id.ends_with(".venv")));
}

#[test]
fn a_click_on_a_title_or_outside_the_list_changes_nothing() {
    let mut person = Person::see_folders();
    let title = find_line(&person, "Projects/data-lab");
    for line in [0, 1, title, 28, 29] {
        assert!(person.click(40, line).is_empty());
        assert_eq!(person.list_ticked().len(), 3, "{line}");
    }
    let effects = person.click(3, find_line(&person, "3 Docker"));
    assert!(matches!(effects[..], [Effect::StartScan(_)]));
    assert_eq!(person.app.screen, Screen::Docker);
}

#[test]
fn a_click_never_confirms() {
    let mut person = Person::see_folders();
    for stage in [Stage::Review, Stage::Confirm] {
        person.press(KeyCode::Enter);
        assert_eq!(person.app.stage, stage);
        for line in 0..30 {
            assert!(person.click(40, line).is_empty());
            assert!(person.click(3, line).is_empty());
        }
        assert_eq!(person.app.stage, stage);
    }
}

#[test]
fn the_wheel_moves_through_the_list() {
    let mut person = Person::see_folders();
    let first = person.name_item_at_cursor().to_string();
    let mut turn = |kind| {
        person.app.update(Message::Mouse(MouseEvent {
            kind,
            column: 40,
            row: 5,
            modifiers: KeyModifiers::NONE,
        }));
        person.name_item_at_cursor().to_string()
    };
    assert_ne!(turn(MouseEventKind::ScrollDown), first);
    assert_eq!(turn(MouseEventKind::ScrollUp), first);
}

#[test]
fn a_double_click_ticks_one_item_once() {
    let mut person = Person::see_folders();
    let line = find_line(&person, "Projects/data-lab") + 1;
    let before = person.list_ticked().len();
    person.click(40, line);
    person.wait(Duration::from_millis(150));
    person.click_now(40, line);
    assert_eq!(person.list_ticked().len(), before + 1);
    person.click(40, line);
    assert_eq!(person.list_ticked().len(), before);
}

fn locate_rows(person: &Person) -> Vec<(usize, String)> {
    let screen = person.look();
    let rows = screen.lines().enumerate();
    let find_name = |line: &str| {
        let start = line.find("folder-")?;
        line.get(start..start + 9).map(ToString::to_string)
    };
    let rows = rows.filter(|(_, line)| line.contains("] "));
    rows.filter_map(|(index, line)| Some((index, find_name(line)?)))
        .collect()
}

#[test]
fn a_click_never_moves_the_list_under_the_pointer() {
    let build = |number: u32| {
        let project = format!("app-{}", number / 3);
        let name = format!("folder-{number}");
        build_folder(&project, &name, "x", Size::Exact(1), 30)
    };
    let folders: Vec<Item> = (10..50).map(build).collect();
    let of_every_place_of_a_title = [27, 28, 29, 30].map(|height| (100, height));
    for (width, height) in [&of_every_place_of_a_title[..], &[(70, 24), (60, 16)]].concat() {
        for line in 0..height {
            let mut person = Person::see(Tool::Purge, folders.clone());
            person.resize(width, height);
            person.press(KeyCode::End);
            person.type_key('a');
            assert!(!person.read_notice().is_empty());
            let shown = locate_rows(&person);
            person.click(40, line);
            let after = locate_rows(&person);
            let is_moved = |(index, name): &&(usize, String)| {
                let mut same_name = after.iter().filter(|(_, other)| other == name);
                same_name.any(|(other, _)| other != index)
            };
            let moved = shown.iter().find(is_moved);
            assert_eq!(moved, None, "{width}x{height}, line {line}\n{after:?}");
        }
    }
}

#[test]
fn the_wheel_clears_a_message_like_a_key() {
    let mut person = Person::see_folders();
    for kind in [MouseEventKind::ScrollDown, MouseEventKind::ScrollUp] {
        person.type_key('a');
        assert!(!person.read_notice().is_empty());
        person.app.update(Message::Mouse(MouseEvent {
            kind,
            column: 40,
            row: 5,
            modifiers: KeyModifiers::NONE,
        }));
        assert!(person.read_notice().is_empty());
    }
}
