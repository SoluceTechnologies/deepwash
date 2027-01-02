use std::path::Path;

use deepwash_core::model::Size;
use deepwash_core::scan::{EntryKind, FolderEntry, FolderState};
use ratatui::crossterm::event::KeyCode;

use super::explorations::{
    GB, MB, READ, ROOT, answer, build_entry, build_listing, finish_walk, list_home, open_videos,
    read_request, see_home, see_home_as, select, start_exploring, start_exploring_as, tell,
};
use super::person::{Person, choose_theme};
use super::recorded::compare;
use crate::tui::explorer::ExplorerNews;
use crate::tui::message::Screen;

const SIZES: [(u16, u16); 4] = [(140, 40), (100, 30), (70, 24), (60, 16)];

fn compare_every_size(mut person: Person, name: &str) {
    for size in SIZES {
        compare(&mut person, name, size);
    }
}

fn list_strange_places() -> Vec<FolderEntry> {
    let mounted = |is_remote| EntryKind::Folder(FolderState::MountPoint { is_remote });
    let unreadable = EntryKind::Folder(FolderState::Unreadable);
    let partly = EntryKind::Folder(FolderState::PartlyRead);
    vec![
        build_entry("containers", partly, Size::AtLeast(61 * GB), 1),
        build_entry("photos", READ, Size::Exact(44 * GB), 90),
        build_entry("lost+found", unreadable, Size::AtLeast(16_384), 900),
        build_entry("backup", mounted(false), Size::Unknown, 1),
        build_entry("office", mounted(true), Size::Unknown, 1),
        build_entry("new folder", EntryKind::FolderNotWalked, Size::Unknown, 0),
        build_entry("latest", EntryKind::Link, Size::Exact(0), 9),
        build_entry("agent.sock", EntryKind::Special, Size::Exact(0), 9),
    ]
}

#[test]
fn the_explorer_during_the_walk() {
    compare_every_size(start_exploring(), "explorer_walking");
}

#[test]
fn a_complete_explorer() {
    compare_every_size(see_home(), "explorer");
}

#[test]
fn an_explorer_three_levels_deep_with_something_selected() {
    let mut person = see_home();
    person.press(KeyCode::End);
    person.press(KeyCode::Up);
    select(&mut person);
    person.press(KeyCode::Home);
    let folders = [
        ("2019", 150 * GB, 2_000),
        (
            "from-the-old-camera-of-grandfather, with every film that he made between 1974 and 1991",
            62 * GB,
            2_900,
        ),
    ];
    for _ in 0..3 {
        let effects = person.press(KeyCode::Enter);
        let entries =
            folders.map(|(name, bytes, days)| build_entry(name, READ, Size::Exact(bytes), days));
        answer(&mut person, &effects, Size::Exact(212 * GB), entries.into());
    }
    compare_every_size(person, "explorer_deep");
}

#[test]
fn the_inside_of_a_selected_folder() {
    let mut person = see_home();
    select(&mut person);
    open_videos(&mut person);
    compare_every_size(person, "explorer_inside");
}

#[test]
fn the_largest_files_of_every_folder() {
    let mut person = see_home();
    person.type_key('t');
    person.press(KeyCode::Down);
    compare_every_size(person, "explorer_largest");
}

#[test]
fn places_that_are_not_counted_or_not_read() {
    let mut person = start_exploring();
    let effects = finish_walk(&mut person);
    let (request, _) = read_request(&effects);
    let size = Size::AtLeast(105 * GB);
    let listing = build_listing(Path::new(ROOT), size, list_strange_places());
    tell(&mut person, ExplorerNews::Opened { request, listing });
    person.press(KeyCode::End);
    compare_every_size(person, "explorer_gaps");
}

#[test]
fn an_explorer_without_colours_in_ascii() {
    let theme = choose_theme(|clues| {
        clues.is_colour_refused = true;
        clues.character_set = "C".into();
    });
    let person = Person::open_with(Screen::Analyze, theme);
    let mut person = see_home_as(start_exploring_as(person));
    person.type_key('/');
    person.type_key('e');
    compare(&mut person, "explorer_ascii", (100, 30));
    assert!(person.look().is_ascii());
}

#[test]
fn a_size_of_a_subfolder_that_runs_ahead_never_passes_100_percent() {
    let mut person = start_exploring();
    let effects = finish_walk(&mut person);
    answer(&mut person, &effects, Size::AtLeast(MB), list_home(37));
    let screen = person.look();
    let before_the_signs = screen
        .split(" %")
        .map(|part| part.split_whitespace().last());
    let shares = before_the_signs.filter_map(|word| word?.trim_start_matches('<').parse().ok());
    let shares: Vec<u32> = shares.collect();
    assert_eq!(shares, [100, 100, 100, 100, 100, 100, 1], "{screen}");
}
