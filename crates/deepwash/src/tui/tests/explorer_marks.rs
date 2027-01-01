use deepwash_core::model::Size;
use deepwash_core::scan::{EntryKind, FolderState};
use ratatui::crossterm::event::KeyCode;

use super::explorations::{
    GB, answer, build_entry, go_to, list_home, list_names, open_videos, read_request, refresh,
    see_home, start_exploring,
};
use crate::tui::message::Effect;

#[test]
fn a_mark_survives_a_change_of_folder_and_is_counted_in_the_title() {
    let mut person = see_home();
    go_to(&mut person, "Music");
    assert!(person.type_key(' ').is_empty());
    let screen = person.look();
    assert!(screen.contains("1 item selected, 18 GB"), "{screen}");
    assert!(screen.contains("[x]"), "{screen}");
    open_videos(&mut person);
    let screen = person.look();
    assert!(screen.contains("1 item selected, 18 GB"), "{screen}");
    assert!(!screen.contains("[x]"), "{screen}");
    person.type_key(' ');
    assert!(person.look().contains("2 items selected, 168 GB"));
    let effects = person.press(KeyCode::Esc);
    answer(&mut person, &effects, Size::Exact(382 * GB), list_home(0));
    person.type_key(' ');
    let screen = person.look();
    assert!(screen.contains("3 items selected, 230 GB"), "{screen}");
    person.type_key('n');
    assert!(!person.look().contains(" selected, "), "{}", person.look());
    assert!(person.read_notice().contains("Unselected 3 items"));
}

#[test]
fn what_is_inside_a_mark_says_so() {
    let mut person = see_home();
    person.type_key(' ');
    open_videos(&mut person);
    let screen = person.look();
    assert!(screen.contains("It is inside '~/Videos', which is selected."));
}

#[test]
fn a_mark_follows_the_size_of_its_folder_and_ends_with_it() {
    let mut person = start_exploring();
    person.type_key(' ');
    assert!(person.look().contains("1 item selected, ≥ 78.4 GB"));
    refresh(&mut person, list_home(0));
    assert!(person.look().contains("1 item selected, 212 GB"));
    let mut entries = list_home(0);
    entries[0].shown.as_mut().unwrap().identity.file += 1;
    refresh(&mut person, entries);
    assert_eq!(person.app.explorer.marks.count(), 0);
    assert!(person.read_notice().contains("No longer selected"));
    assert!(person.read_notice().contains("Videos"));
}

#[test]
fn the_filter_hides_no_mark_without_saying_so() {
    let mut person = see_home();
    go_to(&mut person, "Music");
    person.type_key(' ');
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
    person.type_key(' ');
    assert_eq!(person.app.explorer.marks.count(), 0);
    assert!(person.read_notice().contains("network folder"));
}

#[test]
fn a_click_on_the_box_selects_and_a_click_on_the_name_opens() {
    let mut person = see_home();
    let screen = person.look();
    let line = screen.lines().position(|line| line.contains("Pictures/"));
    let line = u16::try_from(line.unwrap()).unwrap();
    assert!(person.click(28, line).is_empty());
    assert!(person.look().contains("1 item selected, 41 GB"));
    let effects = person.click(60, line);
    assert!(read_request(&effects).1.ends_with("Pictures"));
}

#[test]
fn no_key_of_the_explorer_removes_or_keeps_anything() {
    let mut person = see_home();
    person.type_key(' ');
    for letter in "aynKgmtovcsjkhl r".chars() {
        for effect in person.type_key(letter) {
            assert!(matches!(effect, Effect::Explore(_)), "{effect:?}");
        }
        assert!(person.app.removal.is_none());
    }
}
