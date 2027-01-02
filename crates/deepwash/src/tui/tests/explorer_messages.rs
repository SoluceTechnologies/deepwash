use std::path::Path;

use deepwash_core::model::{Size, Tool};
use ratatui::crossterm::event::KeyCode;

use super::explorations::{
    ROOT, answer, build_entry, build_walked, end_walk, find_walk, finish_walk, list_largest,
    read_request, see_home, start_exploring, start_walk, tell,
};
use super::objects::list_objects;
use super::person::Person;
use crate::exit::Failure;
use crate::tui::explorer::{ExplorerNews, ExplorerTask, Listing, Walked};
use crate::tui::message::{Effect, Screen};

#[test]
fn messages_of_the_explorer_wait_for_its_page() {
    let mut person = see_home();
    person.type_key('r');
    person.open_page(Screen::Docker);
    person.finish_scan(Tool::Docker, list_objects());
    let failure = Failure::usage("the folder went away");
    end_walk(&mut person, Err(failure));
    let problem = Err("the file manager did not answer".into());
    tell(&mut person, ExplorerNews::Revealed(problem));
    assert_eq!(person.read_notice(), "");
    person.open_page(Screen::Analyze);
    let notice = person.read_notice();
    assert!(notice.contains("the folder went away"), "{notice}");
    assert!(notice.contains("did not answer"), "{notice}");
    person.press(KeyCode::Down);
    person.open_page(Screen::Docker);
    person.open_page(Screen::Analyze);
    assert_eq!(person.read_notice(), "");
}

#[test]
fn reading_again_during_the_walk_starts_from_the_beginning() {
    let mut person = start_exploring();
    let effects = person.type_key('r');
    assert!(matches!(
        effects[..],
        [Effect::Explore(ExplorerTask::Walk { .. })]
    ));
}

#[test]
fn a_folder_that_is_not_read_yet_has_its_own_sentence() {
    use deepwash_core::scan::EntryKind;
    let mut person = Person::open(Screen::Analyze);
    let effects = start_walk(&mut person);
    assert_eq!(read_request(&effects).1, Path::new(ROOT));
    let waiting = build_entry("later", EntryKind::FolderNotWalked, Size::Unknown, 1);
    answer(&mut person, &effects, Size::AtLeast(1), vec![waiting]);
    person.press(KeyCode::Enter);
    let notice = person.read_notice();
    assert!(notice.contains("not been read yet"), "{notice}");
}

#[test]
fn no_old_file_has_its_own_sentence() {
    let mut person = see_home();
    person.type_key('r');
    finish_walk(&mut person);
    let walked = Walked {
        oldest: Listing::default(),
        ..build_walked()
    };
    person.type_key('r');
    end_walk(&mut person, Ok(walked));
    person.type_key('o');
    let screen = person.look();
    assert!(
        screen.contains("Every file changed within a year"),
        "{screen}"
    );
}

#[test]
fn news_of_a_walk_that_was_cancelled_change_nothing() {
    let mut person = start_exploring();
    let cancelled = find_walk(&person);
    person.type_key('r');
    let walked = Walked {
        largest: list_largest(Path::new(ROOT)),
        ..build_walked()
    };
    let outcome = Ok(walked);
    let late = ExplorerNews::Ended {
        walk: cancelled,
        outcome,
    };
    assert!(tell(&mut person, late).is_empty());
    assert!(person.app.explorer.is_walking());
    assert!(!person.app.explorer.knows_the_largest);
    let root = "/elsewhere".into();
    let late = ExplorerNews::Started {
        walk: cancelled,
        root,
    };
    assert!(tell(&mut person, late).is_empty());
    assert_eq!(person.app.explorer.root, Path::new(ROOT));
}

#[test]
fn a_folder_that_leads_elsewhere_after_a_second_walk_is_the_new_start() {
    let mut person = see_home();
    person.type_key('r');
    let walked = Walked {
        root: "/home/other".into(),
        ..build_walked()
    };
    end_walk(&mut person, Ok(walked));
    assert_eq!(person.app.explorer.root, Path::new("/home/other"));
}
