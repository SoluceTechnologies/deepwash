use deepwash_core::model::Size;
use deepwash_core::scan::{EntryKind, FolderState};
use ratatui::crossterm::event::KeyCode;

use super::explorations::{
    GB, ROOT, answer, build_entry, finish_walk, go_to, list_home, list_names, name_entry_at_cursor,
    open_videos, read_request, refresh, see_home, select, start_exploring,
};

#[test]
fn nothing_is_selected_while_the_folders_are_read() {
    let mut person = start_exploring();
    select(&mut person);
    assert_eq!(person.app.explorer.marks.count(), 0);
    assert!(person.read_notice().contains("still being read"));
    person.click(28, 4);
    assert_eq!(person.app.explorer.marks.count(), 0);
    let mut person = see_home();
    select(&mut person);
    person.type_key('r');
    for key in [' ', 'n'] {
        person.type_key(key);
        assert_eq!(person.app.explorer.marks.count(), 1);
        assert!(person.read_notice().contains("still being read"));
    }
}

#[test]
fn a_mark_counts_only_for_the_entry_that_was_drawn_in_that_row() {
    for is_clicked in [false, true] {
        let mut person = see_home();
        person.type_key('r');
        person.show();
        let effects = finish_walk(&mut person);
        let mut entries = list_home(0);
        entries[2].size = Size::Exact(900 * GB);
        answer(&mut person, &effects, Size::Exact(1_200 * GB), entries);
        if is_clicked {
            person.click_now(28, 3);
        } else {
            person.press_now(KeyCode::Char(' '));
        }
        assert_eq!(person.app.explorer.marks.count(), 0);
        let notice = person.read_notice();
        assert!(notice.contains("changed just before"), "{notice}");
        select(&mut person);
        assert_eq!(person.app.explorer.marks.count(), 1);
    }
}

#[test]
fn a_key_for_a_row_does_not_count_while_another_folder_opens() {
    let mut person = see_home();
    let opening = person.press(KeyCode::Enter);
    for code in [KeyCode::Char(' '), KeyCode::Enter, KeyCode::Char('c')] {
        assert!(person.press_now(code).is_empty());
    }
    assert!(person.click_now(28, 4).is_empty());
    assert!(person.click_now(60, 5).is_empty());
    assert_eq!(person.app.explorer.marks.count(), 0);
    answer(&mut person, &opening, Size::Exact(GB), Vec::new());
    assert!(person.look().contains("~/Videos"));
}

#[test]
fn going_back_twice_at_once_goes_back_twice() {
    let mut person = see_home();
    open_videos(&mut person);
    let effects = person.press(KeyCode::Enter);
    answer(&mut person, &effects, Size::Exact(GB), Vec::new());
    person.press_now(KeyCode::Left);
    let effects = person.press_now(KeyCode::Left);
    assert_eq!(read_request(&effects).1, std::path::Path::new(ROOT));
    answer(&mut person, &effects, Size::Exact(382 * GB), list_home(0));
    assert_eq!(name_entry_at_cursor(&person), "Videos");
    person.press(KeyCode::Enter);
    let effects = person.press_now(KeyCode::Esc);
    answer(&mut person, &effects, Size::Exact(382 * GB), list_home(0));
    assert_eq!(name_entry_at_cursor(&person), "Videos");
}

#[test]
fn the_cursor_stays_on_an_entry_that_was_selected() {
    let mut person = see_home();
    select(&mut person);
    person.type_key('r');
    let mut entries = list_home(0);
    entries[2].size = Size::Exact(900 * GB);
    refresh(&mut person, entries);
    assert_eq!(list_names(&person)[0], "Pictures");
    assert_eq!(name_entry_at_cursor(&person), "Videos");
}

#[test]
fn when_its_entry_goes_the_cursor_takes_the_nearest_row() {
    let mut person = see_home();
    go_to(&mut person, "Music");
    let row = person.app.explorer.page().cursor;
    let mut entries = list_home(0);
    entries.retain(|entry| entry.name != "Music");
    refresh(&mut person, entries);
    assert_eq!(person.app.explorer.page().cursor, row);
    assert_eq!(name_entry_at_cursor(&person), "old-laptop.img");
    person.press(KeyCode::End);
    refresh(&mut person, list_home(0)[..2].to_vec());
    assert_eq!(name_entry_at_cursor(&person), "Projects");
}

#[test]
fn what_is_inside_a_selected_folder_shows_it_at_every_size() {
    let mut person = see_home();
    select(&mut person);
    open_videos(&mut person);
    for (width, height) in [(140, 40), (100, 30), (70, 24), (60, 16)] {
        person.resize(width, height);
        let screen = person.look();
        assert_eq!(screen.matches("[+]").count(), 2, "{screen}");
        assert!(!screen.contains("[ ]"), "{screen}");
        let line = "'~/Videos' is selected, with everything inside it";
        assert!(screen.contains(line), "{screen}");
    }
    person.resize(100, 30);
    select(&mut person);
    assert_eq!(person.app.explorer.marks.count(), 1);
    assert!(person.read_notice().contains("inside '~/Videos'"));
}

#[test]
fn a_file_of_the_largest_ones_shows_that_its_folder_is_selected() {
    let mut person = see_home();
    select(&mut person);
    person.type_key('t');
    let screen = person.look();
    let rows = screen.lines().filter(|line| line.contains("Videos/2"));
    let rows: Vec<&str> = rows.take(2).collect();
    assert!(rows.iter().all(|row| row.contains("[+]")), "{screen}");
    assert_eq!(screen.matches("[+]").count(), 2, "{screen}");
}

#[test]
fn a_reason_can_be_read_in_a_low_window() {
    let partly = EntryKind::Folder(FolderState::PartlyRead);
    let places = [
        build_entry("link", EntryKind::Link, Size::Exact(0), 1),
        build_entry("containers", partly, Size::AtLeast(GB), 1),
    ];
    let expected = ["This is a link", "could not be read"];
    for (entry, expected) in places.into_iter().zip(expected) {
        let mut person = see_home();
        refresh(&mut person, vec![entry]);
        person.resize(60, 16);
        let screen = person.look();
        assert!(!screen.contains(expected), "{screen}");
        assert!(screen.contains("m more"), "{screen}");
        person.type_key('m');
        assert!(person.look().contains(expected), "{}", person.look());
        person.press(KeyCode::Esc);
        assert!(person.look().contains("Enter open"), "{}", person.look());
    }
}
