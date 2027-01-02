use deepwash_core::model::Size;
use deepwash_core::scan::EntryKind;
use ratatui::crossterm::event::KeyCode;

use super::explorations::{
    GB, answer, build_entry, end_walk, list_names, see_home, start_exploring,
};
use crate::exit::Failure;

#[test]
fn nothing_is_selected_or_opened_on_the_page_of_a_failed_walk() {
    let mut person = start_exploring();
    person.type_key('r');
    end_walk(&mut person, Err(Failure::usage("the folder went away")));
    let screen = person.look();
    assert!(screen.contains("the folder went away"), "{screen}");
    assert!(!screen.contains("Videos"), "{screen}");
    for key in [' ', 'c', 'm', '/', 's'] {
        assert!(person.type_key(key).is_empty(), "{key}");
        assert_eq!(person.app.explorer.marks.count(), 0);
        assert!(!person.look().contains("Videos"), "{}", person.look());
    }
    assert!(person.press(KeyCode::Enter).is_empty());
    assert!(person.click(28, 3).is_empty());
    assert!(person.click(60, 3).is_empty());
    assert_eq!(person.app.explorer.marks.count(), 0);
}

#[test]
fn what_is_typed_while_a_folder_opens_belongs_to_that_folder() {
    let mut person = see_home();
    let opening = person.press(KeyCode::Enter);
    person.press_now(KeyCode::Char('/'));
    for letter in "qn".chars() {
        assert!(person.press_now(KeyCode::Char(letter)).is_empty());
    }
    let names = ["qnap", "other"];
    let entries = names.map(|name| build_entry(name, EntryKind::File, Size::Exact(GB), 1));
    answer(&mut person, &opening, Size::Exact(GB), entries.into());
    assert_eq!(list_names(&person), ["qnap"]);
    assert!(person.press_now(KeyCode::Char('q')).is_empty());
    assert_eq!(person.app.explorer.page().filter, "qnq");
    person.press_now(KeyCode::Esc);
    assert_eq!(list_names(&person).len(), 2);
}

#[test]
fn a_filter_of_the_folder_that_was_left_does_not_follow() {
    let mut person = see_home();
    for letter in "/vid".chars() {
        person.type_key(letter);
    }
    person.press(KeyCode::Enter);
    let opening = person.press(KeyCode::Enter);
    let entry = build_entry("other", EntryKind::File, Size::Exact(GB), 1);
    answer(&mut person, &opening, Size::Exact(GB), vec![entry]);
    assert_eq!(list_names(&person), ["other"]);
    assert!(!person.app.explorer.page().is_typing_filter);
}

#[test]
fn the_order_chosen_while_a_folder_opens_is_the_one_of_that_folder() {
    let mut person = see_home();
    person.type_key('t');
    let opening = person.press(KeyCode::Enter);
    person.press_now(KeyCode::Char('s'));
    let entry = |name, bytes| build_entry(name, EntryKind::File, Size::Exact(bytes), 1);
    let entries = vec![entry("b", 9 * GB), entry("a", GB)];
    answer(&mut person, &opening, Size::Exact(10 * GB), entries);
    assert_eq!(list_names(&person), ["a", "b"]);
}
