use std::time::Duration;

use deepwash_core::model::{ScanEvent, Size, Tool};
use ratatui::crossterm::event::KeyCode;

use super::objects::{build_older_cache, list_objects};
use super::person::Person;
use super::plans::{list_folders, tell_opening};
use crate::exit::{Exit, Failure};
use crate::run::PROTECTED_FOLDERS_AWAITED;
use crate::tui::message::{Effect, Message, Screen, Stage};

fn announce(person: &mut Person, count: usize) {
    for item in list_folders().into_iter().take(count) {
        person
            .app
            .update(Message::Scan(Tool::Purge, ScanEvent::Item(item)));
    }
}

fn scan_again(person: &mut Person) {
    let effects = person.type_key('r');
    assert!(matches!(effects[..], [Effect::StartScan(_)]), "{effects:?}");
}

#[test]
fn opening_a_tool_scans_it_once() {
    let mut person = Person::open(Screen::Purge);
    assert!(person.type_key('r').is_empty());
    assert!(matches!(
        person.type_key('3')[..],
        [Effect::StartScan(Tool::Docker)]
    ));
    assert!(person.type_key('4').is_empty());
    assert_eq!(person.app.screen, Screen::Purge);
}

#[test]
fn sizes_arriving_do_not_move_the_cursor() {
    let mut person = Person::open(Screen::Purge);
    announce(&mut person, 6);
    for _ in 0..3 {
        person.press(KeyCode::Down);
    }
    let wanted = person.name_item_at_cursor().to_string();
    for item in list_folders().into_iter().take(6) {
        person.app.update(Message::Scan(
            Tool::Purge,
            ScanEvent::Sized {
                id: item.id,
                size: Size::Exact(9_999_999_999),
                last_used: None,
                preselected: true,
                added_reasons: Vec::new(),
            },
        ));
        assert_eq!(person.name_item_at_cursor(), wanted);
    }
    let mut sorted = list_folders();
    sorted.reverse();
    person.finish_scan(Tool::Purge, sorted);
    assert_eq!(person.name_item_at_cursor(), wanted);
}

#[test]
fn nothing_is_ticked_or_reviewed_before_the_end_of_the_scan() {
    let mut person = Person::open(Screen::Purge);
    announce(&mut person, 6);
    for code in [
        KeyCode::Char(' '),
        KeyCode::Char('a'),
        KeyCode::Enter,
        KeyCode::Char('K'),
    ] {
        assert!(person.press(code).is_empty());
        assert!(person.read_notice().contains("not complete"));
    }
    assert_eq!(person.app.stage, Stage::List);
    assert!(person.list_ticked().is_empty());
}

#[test]
fn a_new_scan_keeps_what_the_person_chose() {
    let mut person = Person::see_folders();
    person.go_to(".venv");
    person.type_key(' ');
    person.go_to(".next");
    person.type_key(' ');
    let chosen: Vec<String> = person
        .list_ticked()
        .iter()
        .map(|id| id.to_string())
        .collect();
    scan_again(&mut person);
    person.finish_scan(Tool::Purge, list_folders());
    assert_eq!(person.list_ticked(), chosen);
    assert!(person.read_notice().is_empty());
    assert!(person.name_item_at_cursor().ends_with(".next"));
}

#[test]
fn the_older_cache_row_follows_the_person() {
    let row = "build_cache:";
    let later = || {
        let mut objects = list_objects();
        objects.pop();
        objects.push(build_older_cache(tell_opening() + Duration::from_secs(60)));
        objects
    };
    let is_ticked = |person: &Person| person.list_ticked().iter().any(|id| id.starts_with(row));

    let mut untouched = Person::see_objects();
    scan_again(&mut untouched);
    untouched.finish_scan(Tool::Docker, later());
    assert!(is_ticked(&untouched));
    assert!(untouched.read_notice().is_empty());

    let mut unticked = Person::see_objects();
    unticked.go_to(row);
    unticked.type_key(' ');
    scan_again(&mut unticked);
    unticked.finish_scan(Tool::Docker, later());
    assert!(!is_ticked(&unticked));

    let mut ticked = Person::see_objects();
    ticked.go_to(row);
    ticked.type_key(' ');
    ticked.type_key(' ');
    scan_again(&mut ticked);
    ticked.finish_scan(Tool::Docker, later());
    assert!(ticked.read_notice().contains("records unused for 7 days"));
}

#[test]
fn a_tick_on_something_that_changed_is_dropped_and_said() {
    let mut person = Person::see_folders();
    person.go_to(".venv");
    person.type_key(' ');
    scan_again(&mut person);
    let mut changed = list_folders();
    let place = changed
        .iter_mut()
        .find(|item| item.label == ".venv")
        .unwrap();
    if let deepwash_core::model::Target::Path { identity, .. } = &mut place.target {
        identity.file += 1;
    }
    person.finish_scan(Tool::Purge, changed);
    assert!(!person.list_ticked().iter().any(|id| id.ends_with(".venv")));
    assert!(person.read_notice().contains(".venv"));
}

#[test]
fn a_dropped_tick_is_said_on_the_page_of_its_tool_only() {
    let mut person = Person::see_objects();
    person.go_to("build_cache:");
    person.type_key(' ');
    person.type_key(' ');
    scan_again(&mut person);
    person.type_key('4');
    let mut later = list_objects();
    later.pop();
    later.push(build_older_cache(tell_opening() + Duration::from_secs(60)));
    person.finish_scan(Tool::Docker, later);
    assert!(person.read_notice().is_empty());
    person.type_key('3');
    let screen = person.look();
    assert!(
        screen.contains("1 message, m to read: Your selection"),
        "{screen}"
    );
}

#[test]
fn a_kept_folder_stays_out_after_a_new_scan() {
    let mut person = Person::see_folders();
    person.go_to(".next");
    person.type_key('K');
    scan_again(&mut person);
    person.finish_scan(Tool::Purge, list_folders());
    assert!(!person.list_ticked().iter().any(|id| id.ends_with(".next")));
    person.type_key('a');
    assert!(!person.list_ticked().iter().any(|id| id.ends_with(".next")));
}

#[test]
fn a_failed_scan_gives_its_reason_and_its_code() {
    let mut person = Person::open(Screen::Docker);
    let failure = Failure::new(Exit::Unavailable, "no engine answers\nstart one");
    person
        .app
        .update(Message::ScanDone(Tool::Docker, Err(failure)));
    let screen = person.look();
    assert!(screen.contains("no engine answers") && screen.contains("start one"));
    assert_eq!(person.app.conclude(), Exit::Unavailable);
    assert!(person.press(KeyCode::Enter).is_empty());
    scan_again(&mut person);
}

#[test]
fn an_event_that_comes_too_late_changes_nothing() {
    let mut person = Person::see_folders();
    person.press(KeyCode::Enter);
    announce(&mut person, 6);
    person.finish_scan(Tool::Purge, Vec::new());
    assert_eq!(person.list().findings.plan.items.len(), 7);
    assert_eq!(person.app.stage, Stage::Review);
}

#[test]
fn what_the_scan_waits_for_is_shown_above_the_items_found_so_far() {
    let mut person = Person::open(Screen::Purge);
    announce(&mut person, 6);
    assert!(!person.look().contains("Waiting for"));
    let awaited = Message::ScanWaits(Tool::Purge, PROTECTED_FOLDERS_AWAITED.into());
    person.app.update(awaited);
    let screen = person.look();
    assert!(
        screen.contains("Waiting for the protected folders"),
        "{screen}"
    );
    person.finish_scan(Tool::Purge, list_folders());
    assert!(!person.look().contains("Waiting for"));
}
