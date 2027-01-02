use deepwash_core::exec::Report;
use deepwash_core::model::{Target, Tool};

use super::person::Person;
use super::plans::list_folders;
use super::removing::confirm;
use crate::tui::message::Message;

#[test]
fn a_folder_that_is_kept_no_longer_counts_in_what_could_be_freed() {
    let mut person = Person::see_folders();
    let before = person.list().could_be_freed.items;
    person.type_key('K');
    assert_eq!(person.list().could_be_freed.items, before - 1);
    person.type_key('r');
    person.finish_scan(Tool::Purge, list_folders());
    assert_eq!(person.list().could_be_freed.items, before - 1);
}

#[test]
fn a_folder_around_a_kept_one_is_not_promised() {
    let mut folders = list_folders();
    let mut inner = folders[2].clone();
    inner.id.push_str("/gen");
    if let Target::Path { path, .. } = &mut inner.target {
        path.push("gen");
    }
    folders.push(inner);
    let mut person = Person::see(Tool::Purge, folders);
    let before = person.list().could_be_freed.clone();
    person.go_to("shop-api/target/gen");
    person.type_key('K');
    let after = &person.list().could_be_freed;
    assert_eq!(after.items, before.items - 2);
    assert_eq!(
        after.size.known_bytes(),
        before.size.known_bytes() - 980_000_000
    );
}

#[test]
fn a_total_from_before_a_removal_is_not_shown_after_it() {
    let mut person = Person::see_folders();
    assert!(person.app.overview.find_last_total(Tool::Purge).is_some());
    confirm(&mut person);
    person.app.update(Message::Applied(Ok(Report::default())));
    assert!(person.app.overview.find_last_total(Tool::Purge).is_none());
}
