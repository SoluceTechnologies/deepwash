use deepwash_core::model::Size;
use deepwash_core::scan::EntryKind;
use ratatui::crossterm::event::{KeyCode, KeyModifiers, MouseEvent, MouseEventKind};

use super::explorations::{
    GB, answer, build_entry, finish_walk, judge, list_home, read_question, refresh, see_home,
    start_exploring,
};
use super::person::Person;
use crate::tui::message::Message;

fn find_line(person: &Person, wanted: &str) -> u16 {
    let screen = person.look();
    let line = screen.lines().position(|line| line.contains(wanted));
    u16::try_from(line.unwrap_or_else(|| panic!("{wanted}\n{screen}"))).unwrap()
}

fn see_many_files() -> Person {
    let mut person = see_home();
    let files = (0..60).map(|index| {
        let name = format!("file-{index:02}");
        build_entry(&name, EntryKind::File, Size::Exact(GB - index), 1)
    });
    refresh(&mut person, files.collect());
    person
}

fn assert_it_counts_only_when_drawn(mut person: Person, (column, line): (u16, u16)) {
    assert!(person.click_now(column, line).is_empty());
    assert_eq!(person.app.explorer.marks.count(), 0);
    let notice = person.read_notice();
    assert!(notice.contains("changed just before"), "{notice}");
    let asked = person.click(column, line);
    judge(&mut person, read_question(&asked), None);
    assert_eq!(person.app.explorer.marks.count(), 1);
}

#[test]
fn a_click_before_the_page_is_drawn_in_its_new_size_does_not_count() {
    for (earlier, later, column) in [(80, 100, 28), (100, 80, 2)] {
        let mut person = see_home();
        person.resize(earlier, 30);
        person.show();
        person.resize(later, 30);
        assert_it_counts_only_when_drawn(person, (column, 5));
    }
}

#[test]
fn a_click_after_the_filter_opened_does_not_take_the_row_above() {
    let mut person = see_home();
    person.show();
    let line = find_line(&person, "Pictures/");
    person.press(KeyCode::Char('/'));
    assert_it_counts_only_when_drawn(person, (28, line));
    let mut person = see_home();
    person.press(KeyCode::Char('/'));
    assert!(person.click_now(60, line).is_empty());
    assert!(person.read_notice().contains("changed just before"));
}

#[test]
fn a_click_after_a_turn_of_the_wheel_does_not_take_another_row() {
    let mut person = see_many_files();
    person.press(KeyCode::PageDown);
    person.show();
    person.app.update(Message::Mouse(MouseEvent {
        kind: MouseEventKind::ScrollDown,
        column: 40,
        row: 8,
        modifiers: KeyModifiers::NONE,
    }));
    assert_it_counts_only_when_drawn(person, (28, 8));
}

#[test]
fn a_folder_can_be_opened_with_a_click_during_the_walk() {
    let mut person = start_exploring();
    person.show();
    let line = find_line(&person, "Pictures/");
    assert_eq!(person.click_now(60, line).len(), 1);
}

#[test]
fn a_click_on_a_name_opens_only_the_folder_that_stood_there() {
    let mut person = see_home();
    person.type_key('r');
    person.show();
    let line = find_line(&person, "Videos/");
    let mut entries = list_home(0);
    entries[2].size = Size::Exact(900 * GB);
    let effects = finish_walk(&mut person);
    answer(&mut person, &effects, Size::Exact(GB), entries);
    assert!(person.click_now(60, line).is_empty());
    assert!(person.read_notice().contains("changed just before"));
    assert_eq!(person.click(60, line).len(), 1);
}
