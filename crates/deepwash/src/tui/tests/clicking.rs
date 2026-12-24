use ratatui::crossterm::event::{KeyModifiers, MouseEvent, MouseEventKind};

use super::person::Person;
use crate::tui::message::{Effect, Msg, Screen, Stage};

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
    let effects = person.click(3, find_line(&person, "2 Docker"));
    assert!(matches!(effects[..], [Effect::StartScan(_)]));
    assert_eq!(person.app.screen, Screen::Docker);
}

#[test]
fn a_click_never_confirms() {
    let mut person = Person::see_folders();
    for stage in [Stage::Review, Stage::Confirm] {
        person.press(ratatui::crossterm::event::KeyCode::Enter);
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
        person.app.update(Msg::Mouse(MouseEvent {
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
