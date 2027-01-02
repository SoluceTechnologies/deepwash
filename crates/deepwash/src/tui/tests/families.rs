use std::path::PathBuf;

use deepwash_core::model::{Item, State, Target, Tool, WhyNotAvailable};
use deepwash_core::providers::NO_RULE_KNOWS_THEM;
use deepwash_core::rules::Family;
use ratatui::crossterm::event::KeyCode;

use super::caches::list_caches;
use super::overviewing::find_line;
use super::person::Person;
use crate::tui::list::Row;

fn report_folder(name: &str) -> Item {
    let mut item = list_caches().remove(0);
    item.id = format!("/home/zoe/.cache/{name}");
    item.label.clone_from(&item.id);
    if let Target::Path { path, .. } = &mut item.target {
        *path = PathBuf::from(&item.id);
    }
    item.group = NO_RULE_KNOWS_THEM.into();
    item.details.clear();
    item.preselected = false;
    item.state = State::Skipped(WhyNotAvailable::new(
        "no cleanup rule knows it",
        "only shown",
    ));
    item
}

fn see_with_a_reported_folder() -> Person {
    let mut caches = list_caches();
    caches.push(report_folder("strange"));
    Person::see(Tool::Clean, caches)
}

#[test]
fn clean_shows_what_could_be_freed_by_family() {
    let person = Person::see(Tool::Clean, list_caches());
    assert!(find_line(&person, "Developer tools").contains("~3.8 GB could be freed"));
    assert!(find_line(&person, "Browsers").contains("712 MB could be freed"));
    assert!(find_line(&person, "Communication").contains("0 B could be freed"));
    let families = &person.list().could_be_freed.families;
    let names: Vec<Family> = families.iter().map(|(family, _)| *family).collect();
    assert_eq!(names, [Family::Dev, Family::Browsers]);
}

#[test]
fn a_kept_cache_leaves_the_sum_of_its_family() {
    let mut person = Person::see(Tool::Clean, list_caches());
    person.go_to(".npm");
    person.type_key('K');
    assert!(find_line(&person, "Developer tools").contains("~1.5 GB could be freed"));
}

#[test]
fn a_family_has_one_title_and_the_cursor_never_stands_on_it() {
    let mut person = see_with_a_reported_folder();
    let rows = person.list().view.rows.iter();
    assert_eq!(rows.filter(|row| matches!(row, Row::Family(_))).count(), 4);
    for _ in 0..12 {
        assert!(person.list().find_item_at_cursor().is_some());
        person.press(KeyCode::Down);
    }
    person.press(KeyCode::Home);
    person.resize(60, 16);
    assert!(find_line(&person, "Developer tools").contains("could be freed"));
}

#[test]
fn reported_folders_stand_last_and_cannot_be_ticked() {
    let mut person = see_with_a_reported_folder();
    person.resize(100, 40);
    let screen = person.look();
    let title = screen.find("Never removed by Deepwash").unwrap();
    assert!(screen.find("Communication").unwrap() < title, "{screen}");
    let (_, after) = screen.split_at(title);
    assert!(after.contains(NO_RULE_KNOWS_THEM), "{screen}");
    let row = find_line(&person, ".cache/strange");
    assert!(row.contains("[-]") && row.ends_with("only shown"), "{row}");
    person.go_to("strange");
    person.type_key(' ');
    assert!(!person.list_ticked().iter().any(|id| id.contains("strange")));
    assert_eq!(person.list().could_be_freed.items, 6);
}
