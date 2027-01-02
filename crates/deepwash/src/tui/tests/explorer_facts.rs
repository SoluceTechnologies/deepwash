use deepwash_core::model::Size;
use deepwash_core::scan::{EntryKind, FolderEntry, FolderState};
use ratatui::crossterm::event::KeyCode;

use super::explorations::{
    GB, answer, build_entry, list_home, open_videos, refresh, see_home, select,
};

#[test]
fn a_mark_below_a_folder_that_went_or_was_replaced_is_dropped_by_name() {
    for is_replaced in [false, true] {
        let mut person = see_home();
        open_videos(&mut person);
        select(&mut person);
        let mut entries = list_home(0);
        if is_replaced {
            let kind = EntryKind::FolderNotWalked;
            entries[0] = build_entry("Videos", kind, Size::Unknown, 1);
        } else {
            entries.remove(0);
        }
        let effects = person.press(KeyCode::Esc);
        answer(&mut person, &effects, Size::Exact(GB), entries);
        assert_eq!(person.app.explorer.marks.count(), 0);
        assert!(person.read_notice().contains("2019"));
    }
    let mut person = see_home();
    open_videos(&mut person);
    select(&mut person);
    let effects = person.press(KeyCode::Esc);
    answer(&mut person, &effects, Size::Exact(GB), list_home(0));
    assert_eq!(person.app.explorer.marks.count(), 1);
}

#[test]
fn only_what_was_read_whole_can_be_selected_and_the_details_say_why() {
    let partly = EntryKind::Folder(FolderState::PartlyRead);
    let places = [
        (partly, Size::AtLeast(GB), "A part of it could not be read"),
        (EntryKind::Special, Size::Exact(0), "not an ordinary file"),
        (
            EntryKind::FolderNotWalked,
            Size::Unknown,
            "size is not known",
        ),
    ];
    for (kind, size, reason) in places {
        let mut person = see_home();
        refresh(&mut person, vec![build_entry("place", kind, size, 1)]);
        let screen = person.look();
        assert!(screen.contains("[-]"), "{screen}");
        assert!(screen.contains(reason), "{screen}");
        select(&mut person);
        assert_eq!(person.app.explorer.marks.count(), 0);
        let notice = person.read_notice();
        assert!(notice.contains(reason), "{notice}");
    }
}

#[test]
fn the_number_of_files_counts_and_the_size_of_shared_files_does_not() {
    type Change = fn(&mut FolderEntry);
    let changes: [(Change, usize); 3] = [
        (|entry| entry.files += 1, 0),
        (|entry| entry.size = Size::Exact(GB), 1),
        (|entry| entry.shown.as_mut().unwrap().len += 4_096, 1),
    ];
    for (change, expected) in changes {
        let mut person = see_home();
        let mut entries = list_home(0);
        entries[0].holds_shared_files = true;
        refresh(&mut person, entries.clone());
        person.press(KeyCode::Home);
        select(&mut person);
        assert_eq!(person.app.explorer.marks.count(), 1);
        change(&mut entries[0]);
        refresh(&mut person, entries);
        assert_eq!(person.app.explorer.marks.count(), expected);
    }
}
