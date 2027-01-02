use ratatui::crossterm::event::KeyCode;

use super::person::Person;
use crate::tui::message::Stage;

#[test]
fn every_page_can_be_drawn_in_every_size() {
    let mut person = Person::see_objects();
    for page in 0..6 {
        for width in (1..=64).chain([88, 89, 90, 91, 200, 500]) {
            for height in (1..=24).chain([60, 200]) {
                person.resize(width, height);
                person.draw();
            }
        }
        person.resize(100, 30);
        let code = match page {
            0 => KeyCode::Char('?'),
            1 => KeyCode::Esc,
            _ => KeyCode::Enter,
        };
        person.press(code);
    }
    assert_eq!(person.app.stage, Stage::Progress);
}

#[test]
fn a_new_size_loses_nothing() {
    let mut person = Person::see_folders();
    person.go_to(".venv");
    person.type_key(' ');
    let before = person.look();
    for (width, height) in [(1, 1), (60, 16), (30, 200), (89, 16), (300, 90), (100, 30)] {
        person.resize(width, height);
    }
    assert_eq!(person.look(), before);
}

#[test]
fn the_cursor_stays_in_sight_in_every_height() {
    let mut person = Person::see_folders();
    for height in 16..40 {
        person.resize(100, height);
        for code in [KeyCode::End, KeyCode::Home] {
            person.press(code);
            let screen = person.look();
            let at_cursor = screen.lines().filter(|line| line.contains("│›["));
            assert_eq!(at_cursor.count(), 1, "{height}\n{screen}");
        }
    }
}

#[test]
fn the_title_never_runs_into_the_count() {
    for width in 60..=110 {
        for mut person in [Person::see_folders(), Person::see_objects()] {
            person.resize(width, 24);
            let screen = person.look();
            let title = screen.lines().find(|line| line.contains(" selected, "));
            let (before, _) = title.unwrap().split_once("3 items selected").unwrap();
            assert!(before.ends_with("  "), "{width}: {screen}");
        }
    }
}
