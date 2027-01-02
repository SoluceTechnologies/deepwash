use std::path::{Path, PathBuf};

use deepwash_core::model::Size;
use deepwash_core::scan::EntryKind;
use ratatui::crossterm::event::KeyCode;

use super::explorations::{
    GB, MB, ROOT, answer, build_entry, build_walked, end_walk, list_home, name_entry_at_cursor,
    read_request, refresh, see_home, select, start_exploring, tell,
};
use super::person::{Person, write_separators_alike};
use crate::exit::{Exit, Failure};
use crate::tui::explorer::{ExplorerNews, ExplorerTask};
use crate::tui::message::{Effect, Screen};

#[test]
fn the_largest_and_the_old_files_open_their_folder() {
    let mut person = start_exploring();
    person.type_key('t');
    assert!(
        person
            .read_notice()
            .contains("known when every folder was read")
    );
    let mut person = see_home();
    person.type_key('o');
    let screen = person.look();
    assert!(screen.contains("old files"), "{screen}");
    assert!(screen.contains("did not change for a year"), "{screen}");
    assert!(!screen.contains("europe.pbf"), "{screen}");
    person.type_key('t');
    assert!(person.look().contains("europe.pbf"), "{}", person.look());
    person.press(KeyCode::Down);
    select(&mut person);
    assert!(person.look().contains("1 item selected, 9.4 GB"));
    let effects = person.press(KeyCode::Enter);
    let (_, folder) = read_request(&effects);
    assert!(folder.ends_with("may"), "{folder:?}");
    let files = ["another.mkv", "wedding.mkv"];
    let files = files.map(|name| build_entry(name, EntryKind::File, Size::Exact(GB), 2_800));
    answer(&mut person, &effects, Size::Exact(2 * GB), files.into());
    assert_eq!(name_entry_at_cursor(&person), "wedding.mkv");
    person.type_key('t');
    assert!(person.press(KeyCode::Esc).is_empty());
    assert_eq!(name_entry_at_cursor(&person), "wedding.mkv");
}

#[test]
fn a_path_is_copied_whole_or_not_at_all() {
    let mut person = see_home();
    let effects = person.type_key('c');
    let expected = Path::new(ROOT).join("Videos");
    let expected = expected.to_str().unwrap();
    let [Effect::Explore(ExplorerTask::Copy(copied))] = &effects[..] else {
        panic!("{effects:?}");
    };
    assert_eq!(copied, expected);
    let shown = write_separators_alike(expected);
    assert!(person.read_notice().contains(&shown));
    for hostile in ["a\nrm -rf b", "a\u{1b}]52;c;AA==\u{7}", "a\u{202e}b"] {
        let entry = build_entry(hostile, EntryKind::File, Size::Exact(1), 1);
        refresh(&mut person, vec![entry]);
        assert!(person.type_key('c').is_empty());
        assert!(person.read_notice().contains("not copied"));
    }
}

#[test]
fn the_file_manager_is_offered_only_where_it_can_open() {
    let mut person = see_home();
    person.resize(140, 40);
    assert!(!person.look().contains("v file manager"));
    assert!(person.type_key('v').is_empty());
    assert!(person.read_notice().contains("not opened from here"));
    person.app.explorer.can_reveal = true;
    person.press(KeyCode::Down);
    assert!(
        person.look().contains("v file manager"),
        "{}",
        person.look()
    );
    let effects = person.type_key('v');
    let expected = Path::new(ROOT).join("Projects");
    assert!(matches!(
        &effects[..],
        [Effect::Explore(ExplorerTask::Reveal(path))] if *path == expected
    ));
    let problem = Err("the file manager could not be opened".into());
    tell(&mut person, ExplorerNews::Revealed(problem));
    assert!(person.read_notice().contains("could not be opened"));
}

#[test]
fn a_folder_that_cannot_be_read_is_told_and_gives_its_code() {
    let mut person = Person::open(Screen::Analyze);
    let failure = Failure::usage("'/gone' is not a folder that can be read");
    end_walk(&mut person, Err(failure.clone()));
    assert!(person.look().contains("'/gone' is not a folder"));
    assert!(person.look().contains("r read again"), "{}", person.look());
    assert_eq!(person.app.conclude(), Exit::BadUsage);
    assert_eq!(person.type_key('r').len(), 1);
    let mut elsewhere = Person::open(Screen::Overview);
    elsewhere.open_page(Screen::Analyze);
    end_walk(&mut elsewhere, Err(failure));
    assert_eq!(elsewhere.app.conclude(), Exit::Success);
}

#[test]
fn a_part_that_could_not_be_read_is_told_beside_the_total() {
    let mut person = start_exploring();
    let walked = build_walked();
    let effects = end_walk(&mut person, Ok(walked));
    answer(&mut person, &effects, Size::AtLeast(900 * MB), list_home(0));
    let screen = person.look();
    assert!(screen.contains("≥ 900 MB"), "{screen}");
    assert!(screen.contains("a part could not be read"), "{screen}");
    let folder = PathBuf::from(ROOT);
    assert_eq!(person.app.explorer.page().listing.folder, folder);
}

#[test]
fn the_keys_of_the_other_lists_say_why_they_do_nothing_here() {
    let mut person = see_home();
    for (key, expected) in [
        ('K', "What you do not select stays"),
        ('a', "choose each file or folder yourself"),
        ('g', "s sorts them"),
    ] {
        assert!(person.type_key(key).is_empty());
        let notice = person.read_notice();
        assert!(notice.contains(expected), "{key}: {notice}");
        assert_eq!(person.app.explorer.marks.count(), 0);
    }
}

#[test]
fn a_root_login_is_warned_above_the_explorer() {
    let mut person = see_home();
    assert!(!person.look().contains("administrator account"));
    person.app.explorer.warning = Some("this is the administrator account");
    assert!(
        person
            .look()
            .contains(" ! this is the administrator account")
    );
}
