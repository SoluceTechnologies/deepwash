use std::path::Path;

use deepwash_core::model::Size;
use deepwash_core::scan::{EntryKind, FolderState};
use ratatui::crossterm::event::KeyCode;

use super::explorations::{
    GB, ROOT, answer, build_entry, build_listing, end_walk, finish_walk, go_to, list_home,
    list_names, name_entry_at_cursor, open_videos, read_request, refresh, see_home,
    start_exploring, start_walk, tell,
};
use super::person::Person;
use crate::exit::Failure;
use crate::tui::explorer::{ExplorerNews, ExplorerTask};
use crate::tui::message::{Effect, Screen};

#[test]
fn the_page_reads_the_folders_once_and_again_only_when_asked() {
    let mut person = Person::open(Screen::Overview);
    let effects = person.open_page(Screen::Analyze);
    assert!(matches!(
        effects[..],
        [Effect::Explore(ExplorerTask::Walk { .. })]
    ));
    assert!(person.look().contains("Reading the folders"));
    person.open_page(Screen::Overview);
    assert!(person.open_page(Screen::Analyze).is_empty());
    let effects = start_walk(&mut person);
    assert_eq!(read_request(&effects).1, Path::new(ROOT));
}

#[test]
fn the_largest_folder_is_first_and_keeps_the_cursor_while_sizes_grow() {
    let mut person = start_exploring();
    assert_eq!(list_names(&person)[..2], ["Videos", "Projects"]);
    assert_eq!(name_entry_at_cursor(&person), "Videos");
    let mut grown = list_home(0);
    grown[2].size = Size::AtLeast(900 * GB);
    refresh(&mut person, grown.clone());
    assert_eq!(list_names(&person)[..2], ["Pictures", "Videos"]);
    assert_eq!(name_entry_at_cursor(&person), "Pictures");
    go_to(&mut person, "Music");
    grown[3].size = Size::AtLeast(500 * GB);
    refresh(&mut person, grown);
    assert_eq!(list_names(&person)[..2], ["Pictures", "Music"]);
    assert_eq!(name_entry_at_cursor(&person), "Music");
}

#[test]
fn going_back_returns_to_the_same_row() {
    let mut person = see_home();
    go_to(&mut person, "Pictures");
    let effects = person.press(KeyCode::Right);
    let (_, opened) = read_request(&effects);
    assert_eq!(opened, Path::new(ROOT).join("Pictures"));
    answer(&mut person, &effects, Size::Exact(GB), Vec::new());
    assert!(person.look().contains("~/Pictures"), "{}", person.look());
    assert!(person.look().contains("This folder is empty."));
    for key in [KeyCode::Esc, KeyCode::Left] {
        let effects = person.press(key);
        answer(&mut person, &effects, Size::Exact(382 * GB), list_home(0));
        assert_eq!(name_entry_at_cursor(&person), "Pictures");
        let effects = person.press(KeyCode::Enter);
        answer(&mut person, &effects, Size::Exact(GB), Vec::new());
    }
}

#[test]
fn nothing_leads_above_the_analysed_folder() {
    let mut person = see_home();
    assert!(person.press(KeyCode::Esc).is_empty());
    assert_eq!(person.app.screen, Screen::Analyze);
    assert!(person.press(KeyCode::Left).is_empty());
    assert!(person.press(KeyCode::Tab).is_empty());
    assert_eq!(person.app.explorer.page().listing.folder, Path::new(ROOT));
}

#[test]
fn a_mount_cannot_be_opened_and_says_why() {
    let places = [
        (FolderState::MountPoint { is_remote: false }, "Another disk"),
        (
            FolderState::MountPoint { is_remote: true },
            "network folder",
        ),
        (FolderState::Unreadable, "cannot read this folder"),
    ];
    for (state, expected) in places {
        let mut person = see_home();
        let kind = EntryKind::Folder(state);
        let size = if state == FolderState::Unreadable {
            Size::AtLeast(4_096)
        } else {
            Size::Unknown
        };
        refresh(&mut person, vec![build_entry("backup", kind, size, 1)]);
        assert!(person.look().contains(expected), "{}", person.look());
        assert!(person.press(KeyCode::Enter).is_empty());
        assert!(person.read_notice().contains(expected));
    }
}

#[test]
fn old_results_stay_visible_while_a_folder_is_read_again() {
    let mut person = see_home();
    go_to(&mut person, "Pictures");
    let effects = person.type_key('r');
    assert!(matches!(
        effects[..],
        [Effect::Explore(ExplorerTask::Walk { .. })]
    ));
    let screen = person.look();
    assert!(screen.contains("reading again"), "{screen}");
    assert!(screen.contains("382 GB") && screen.contains("Videos/"));
    let failure = Failure::usage("the folder went away");
    end_walk(&mut person, Err(failure));
    let screen = person.look();
    assert!(screen.contains("Videos/"), "{screen}");
    assert!(person.read_notice().contains("the folder went away"));
    assert!(!screen.contains("reading again"), "{screen}");
    person.type_key('r');
    refresh(&mut person, list_home(0));
    assert_eq!(name_entry_at_cursor(&person), "Pictures");
}

#[test]
fn an_answer_about_a_folder_that_was_left_changes_nothing() {
    let mut person = see_home();
    let first = person.press(KeyCode::Enter);
    let second = person.press(KeyCode::Esc);
    answer(&mut person, &second, Size::Exact(382 * GB), list_home(0));
    answer(&mut person, &first, Size::Exact(9 * GB), Vec::new());
    let folder = &person.app.explorer.page().listing.folder;
    assert_eq!(folder, Path::new(ROOT));
    assert_eq!(list_names(&person).len(), 7);
}

#[test]
fn a_folder_that_went_leads_to_the_nearest_one_above() {
    let mut person = see_home();
    open_videos(&mut person);
    person.type_key('r');
    let effects = finish_walk(&mut person);
    let (request, folder) = read_request(&effects);
    assert!(folder.ends_with("Videos"));
    let listing = build_listing(Path::new(ROOT), Size::Exact(GB), list_home(0));
    tell(&mut person, ExplorerNews::Opened { request, listing });
    assert!(person.read_notice().contains("no longer there"));
    assert_eq!(list_names(&person).len(), 7);
}
