use deepwash_core::model::{Item, Tool};

use super::person::Person;
use super::plans::list_folders;
use crate::exit::{Exit, Failure};
use crate::tui::message::Msg;

fn list_folders_without(name: &str) -> Vec<Item> {
    let mut folders = list_folders();
    folders.retain(|item| !item.id.ends_with(name));
    folders
}

fn scan_again(person: &mut Person, folders: Vec<Item>) {
    person.type_key('r');
    person.finish_scan(Tool::Purge, folders);
}

fn is_ticked(person: &Person, name: &str) -> bool {
    person.list_ticked().iter().any(|id| id.ends_with(name))
}

#[test]
fn a_choice_survives_a_scan_that_misses_the_item() {
    let mut person = Person::see_folders();
    person.go_to(".next");
    person.type_key(' ');
    person.go_to(".venv");
    person.type_key(' ');
    let mut folders = list_folders_without(".next");
    folders.retain(|item| item.label != ".venv");
    scan_again(&mut person, folders.clone());
    assert!(
        person.read_notice().contains(".venv"),
        "{}",
        person.read_notice()
    );
    assert!(!person.read_notice().contains(".next"));
    scan_again(&mut person, folders);
    assert!(person.read_notice().is_empty(), "{}", person.read_notice());
    scan_again(&mut person, list_folders());
    assert!(!is_ticked(&person, ".next") && is_ticked(&person, ".venv"));
}

#[test]
fn a_choice_survives_a_scan_that_fails_and_an_item_that_a_filter_hides() {
    let mut person = Person::see_folders();
    person.go_to(".next");
    person.type_key(' ');
    person.type_key('r');
    let failure = Failure::new(Exit::Unavailable, "no answer");
    person.app.update(Msg::ScanDone(Tool::Purge, Err(failure)));
    scan_again(&mut person, list_folders_without(".next"));
    scan_again(&mut person, list_folders());
    assert!(!is_ticked(&person, ".next"));
}

#[test]
fn a_ticked_item_that_disappeared_is_named_in_the_messages_too() {
    let mut person = Person::see_folders();
    scan_again(&mut person, list_folders_without("shop-front/node_modules"));
    let notice = person.read_notice();
    assert!(
        notice.contains("no longer") && notice.contains("node_modules"),
        "{notice}"
    );
    person.type_key('m');
    assert!(person.look().contains("node_modules"));
}

#[test]
fn what_was_removed_is_neither_missed_nor_remembered() {
    use deepwash_core::exec::{ApplyEvent, Report};
    use deepwash_core::journal::Outcome;
    use deepwash_core::model::Size;
    use ratatui::crossterm::event::KeyCode;

    let mut person = Person::see_folders();
    person.go_to("data-lab/.venv");
    person.type_key(' ');
    for _ in 0..3 {
        person.press(KeyCode::Enter);
    }
    let ids: Vec<String> = person
        .list_ticked()
        .iter()
        .map(|id| id.to_string())
        .collect();
    for id in ids {
        let outcome = Outcome::Removed;
        let freed = Size::Exact(1);
        person
            .app
            .update(Msg::Apply(ApplyEvent::Finished { id, outcome, freed }));
    }
    person.app.update(Msg::Applied(Ok(Report::default())));
    person.press(KeyCode::Enter);
    let mut left = list_folders();
    left.retain(|item| !item.preselected && item.label != ".venv");
    person.finish_scan(Tool::Purge, left);
    assert!(person.read_notice().is_empty(), "{}", person.read_notice());
    scan_again(&mut person, list_folders());
    assert!(!is_ticked(&person, ".venv"));
}

#[test]
fn unticking_everything_counts_for_absent_items_too() {
    let mut person = Person::see_folders();
    person.go_to(".venv");
    person.type_key(' ');
    let mut folders = list_folders();
    folders.retain(|item| item.label != ".venv");
    scan_again(&mut person, folders);
    person.type_key('n');
    scan_again(&mut person, list_folders());
    assert!(
        person.list_ticked().is_empty(),
        "{:?}",
        person.list_ticked()
    );
}
