use std::path::Path;

use deepwash_core::model::Size;
use deepwash_core::scan::{EntryKind, FolderEntry, FolderState};
use ratatui::crossterm::event::KeyCode;

use super::explorations::{
    GB, ROOT, answer, build_entry, build_listing, build_walked, end_walk, go_to, judge, list_home,
    list_names, open_videos, read_question, read_request, refresh, see_home, select,
};
use super::plans::tell_opening;
use crate::tui::message::Effect;

#[test]
fn a_mark_survives_a_change_of_folder_and_is_counted_in_the_title() {
    let mut person = see_home();
    go_to(&mut person, "Music");
    select(&mut person);
    let screen = person.look();
    assert!(screen.contains("1 item selected, 18 GB"), "{screen}");
    assert!(screen.contains("[x]"), "{screen}");
    open_videos(&mut person);
    let screen = person.look();
    assert!(screen.contains("1 item selected, 18 GB"), "{screen}");
    assert!(!screen.contains("[x]"), "{screen}");
    select(&mut person);
    assert!(person.look().contains("2 items selected, 168 GB"));
    let effects = person.press(KeyCode::Esc);
    answer(&mut person, &effects, Size::Exact(382 * GB), list_home(0));
    select(&mut person);
    let screen = person.look();
    assert!(screen.contains("3 items selected, 230 GB"), "{screen}");
    person.type_key('n');
    assert!(!person.look().contains(" selected, "), "{}", person.look());
    assert!(person.read_notice().contains("Unselected 3 items"));
}

#[test]
fn what_is_inside_a_mark_says_so() {
    let mut person = see_home();
    select(&mut person);
    open_videos(&mut person);
    let screen = person.look();
    assert!(screen.contains("It is inside '~/Videos', which is selected."));
}

#[test]
fn a_mark_ends_by_name_when_what_was_shown_is_no_longer_true() {
    type Change = fn(&mut FolderEntry);
    let changes: [Change; 4] = [
        |entry| entry.shown.as_mut().unwrap().identity.file += 1,
        |entry| entry.size = Size::Exact(213 * GB),
        |entry| entry.newest = Some(tell_opening()),
        |entry| entry.name = "Renamed".into(),
    ];
    for change in changes {
        let mut person = see_home();
        select(&mut person);
        refresh(&mut person, list_home(0));
        assert!(person.look().contains("1 item selected, 212 GB"));
        let mut entries = list_home(0);
        change(&mut entries[0]);
        refresh(&mut person, entries);
        assert_eq!(person.app.explorer.marks.count(), 0);
        let notice = person.read_notice();
        assert!(notice.contains("No longer selected"), "{notice}");
        assert!(notice.contains("Videos"), "{notice}");
    }
}

#[test]
fn a_mark_that_the_new_walk_did_not_find_unchanged_is_named() {
    let mut person = see_home();
    select(&mut person);
    let walked = build_walked();
    let effects = end_walk(&mut person, Ok(walked));
    assert_eq!(person.app.explorer.marks.count(), 0);
    assert!(person.read_notice().contains("Videos"));
    answer(&mut person, &effects, Size::Exact(GB), list_home(0));
    assert!(!person.look().contains("[x]"));
}

#[test]
fn a_row_shows_as_selected_only_what_was_selected() {
    let mut person = see_home();
    go_to(&mut person, "old-laptop.img");
    select(&mut person);
    person.type_key('t');
    assert!(person.look().contains("[x]"), "{}", person.look());
    person.type_key('t');
    person.type_key('n');
    person.type_key('t');
    person.press(KeyCode::Home);
    select(&mut person);
    person.type_key('t');
    assert!(person.look().contains("[x]"), "{}", person.look());
    let mut replaced = list_home(0);
    replaced[5].shown.as_mut().unwrap().identity.file += 1;
    let page = build_listing(Path::new(ROOT), Size::Exact(GB), replaced);
    let marks = &person.app.explorer.marks;
    let path = page.locate(&page.entries[5]);
    assert!(marks.is_marked(&path) && !marks.holds(&path, &page.entries[5]));
}

#[test]
fn the_filter_hides_no_mark_without_saying_so() {
    let mut person = see_home();
    go_to(&mut person, "Music");
    select(&mut person);
    for letter in "/PI".chars() {
        person.type_key(letter);
    }
    assert_eq!(list_names(&person), ["Pictures"]);
    let screen = person.look();
    let expected = "1 of 7 shown, 1 item hidden and still selected";
    assert!(screen.contains(expected), "{screen}");
    person.press(KeyCode::Enter);
    person.press(KeyCode::Esc);
    assert_eq!(list_names(&person).len(), 7);
    assert!(!person.look().contains("still selected"));
    person.type_key('/');
    person.type_key('q');
    assert!(person.look().contains("Nothing matches the filter."));
}

#[test]
fn a_mount_cannot_be_marked() {
    let mut person = see_home();
    let kind = EntryKind::Folder(FolderState::MountPoint { is_remote: true });
    refresh(
        &mut person,
        vec![build_entry("backup", kind, Size::Unknown, 1)],
    );
    assert!(person.look().contains("[-]"));
    select(&mut person);
    assert_eq!(person.app.explorer.marks.count(), 0);
    assert!(person.read_notice().contains("network folder"));
}

#[test]
fn a_click_on_the_box_selects_and_a_click_on_the_name_opens() {
    let mut person = see_home();
    let screen = person.look();
    let line = screen.lines().position(|line| line.contains("Pictures/"));
    let line = u16::try_from(line.unwrap()).unwrap();
    let asked = person.click(28, line);
    judge(&mut person, read_question(&asked), None);
    assert!(person.look().contains("1 item selected, 41 GB"));
    let effects = person.click(60, line);
    assert!(read_request(&effects).1.ends_with("Pictures"));
}

#[test]
fn no_key_of_the_explorer_removes_or_keeps_anything() {
    let mut person = see_home();
    select(&mut person);
    for letter in "aynKgmtovcsjkhl r".chars() {
        for effect in person.type_key(letter) {
            assert!(matches!(effect, Effect::Explore(_)), "{effect:?}");
        }
        assert!(person.app.removal.is_none());
    }
}

#[test]
fn a_folder_without_known_facts_cannot_be_selected() {
    let mut person = see_home();
    let new = build_entry("new", EntryKind::FolderNotWalked, Size::Unknown, 1);
    refresh(&mut person, vec![new]);
    assert!(person.look().contains("[-]"), "{}", person.look());
    select(&mut person);
    assert_eq!(person.app.explorer.marks.count(), 0);
    let notice = person.read_notice();
    assert!(notice.contains("its size is not known"), "{notice}");
}
