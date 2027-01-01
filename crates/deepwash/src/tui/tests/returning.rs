use deepwash_core::model::{Item, Risk, State, Target, Tool};

use super::objects::list_objects;
use super::person::Person;
use super::plans::list_folders;
use crate::exit::{Exit, Failure};
use crate::tui::list::ChangedTicks;
use crate::tui::message::Message;
use crate::tui::text::say_changed_ticks;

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
    person
        .app
        .update(Message::ScanDone(Tool::Purge, Err(failure)));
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
    let outcomes = [Outcome::Removed, Outcome::Trashed];
    for (id, outcome) in ids.into_iter().zip(outcomes.into_iter().cycle()) {
        let freed = Size::Exact(1);
        person
            .app
            .update(Message::Apply(ApplyEvent::Finished { id, outcome, freed }));
    }
    person.app.update(Message::Applied(Ok(Report::default())));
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

#[test]
fn a_missing_item_is_named_with_its_place() {
    let mut person = Person::see_folders();
    scan_again(&mut person, list_folders_without("old-game/target"));
    let notice = person.read_notice();
    assert!(notice.contains("Projects/old-game/target"), "{notice}");

    let mut person = Person::see_objects();
    person.type_key('r');
    let mut objects = list_objects();
    objects.retain(|item| item.label != "shop-web-1");
    person.finish_scan(Tool::Docker, objects);
    let notice = person.read_notice();
    let expected = "shop-web-1 in Containers (default)";
    assert!(notice.contains(expected), "{notice}");
}

#[test]
fn a_dropped_tick_is_named_with_its_place() {
    let mut person = Person::see_folders();
    person.go_to("shop-api/target");
    person.type_key(' ');
    let mut folders = list_folders();
    let place = folders.iter_mut().find(|item| item.id.contains("shop-api"));
    if let Some(Target::Path { identity, .. }) = place.map(|item| &mut item.target) {
        identity.file += 1;
    }
    scan_again(&mut person, folders);
    let notice = person.read_notice();
    assert!(notice.contains("Projects/shop-api/target"), "{notice}");
}

#[test]
fn an_item_ticked_by_hand_that_comes_back_ticked_is_said() {
    let mut person = Person::see_folders();
    person.go_to(".terragrunt-cache");
    person.type_key(' ');
    scan_again(&mut person, list_folders_without(".terragrunt-cache"));
    assert!(person.read_notice().contains("no longer"));
    scan_again(&mut person, list_folders());
    assert!(is_ticked(&person, ".terragrunt-cache"));
    let notice = person.read_notice();
    assert!(
        notice.contains("selected again") && notice.contains("data-lab/.terragrunt-cache"),
        "{notice}"
    );
    person.type_key('m');
    assert!(person.look().contains("selected again"));
    scan_again(&mut person, list_folders());
    assert!(person.read_notice().is_empty(), "{}", person.read_notice());
}

#[test]
fn unticking_everything_counts_for_an_absent_item_that_only_the_scan_had_ticked() {
    let mut person = Person::see_folders();
    scan_again(&mut person, list_folders_without("old-game/target"));
    person.type_key('n');
    scan_again(&mut person, list_folders());
    assert!(
        person.list_ticked().is_empty(),
        "{:?}",
        person.list_ticked()
    );

    let mut untouched = Person::see_folders();
    scan_again(&mut untouched, list_folders_without("old-game/target"));
    scan_again(&mut untouched, list_folders());
    assert!(is_ticked(&untouched, "old-game/target"));
}

#[test]
fn an_item_that_comes_back_protected_is_not_said_to_be_ticked_again() {
    let mut person = Person::see_folders();
    person.go_to(".venv");
    person.type_key(' ');
    scan_again(&mut person, list_folders_without("data-lab/.venv"));
    let mut folders = list_folders();
    for item in folders.iter_mut().filter(|item| item.label == ".venv") {
        item.state = State::Protected("a program runs there".into());
    }
    scan_again(&mut person, folders);
    let notice = person.read_notice();
    assert!(!notice.contains("selected again"), "{notice}");
    assert!(
        notice.contains("dropped") && notice.contains("data-lab/.venv"),
        "{notice}"
    );
}

#[test]
fn what_is_ticked_again_is_said_first() {
    let list = |start: &str| (0..9).map(|index| format!("{start}-{index}")).collect();
    let text = say_changed_ticks(&ChangedTicks {
        dropped: list("dropped"),
        no_longer_listed: list("gone"),
        ticked_again: list("back"),
    });
    let places = ["back-0", "dropped-0", "gone-0"].map(|name| text.find(name).unwrap());
    assert!(places.is_sorted(), "{text}");
}

fn list_folders_with_risk(name: &str, risk: Risk) -> Vec<Item> {
    let mut folders = list_folders();
    let mut named = folders.iter_mut().filter(|item| item.id.ends_with(name));
    named.next().unwrap().risk = risk;
    folders
}

#[test]
fn a_tick_made_before_the_folder_became_data_is_dropped_and_named() {
    let name = "data-lab/.venv";
    let without = || list_folders_without(name);
    for scans_between in [Vec::new(), vec![without()]] {
        let mut person = Person::see_folders();
        person.go_to(name);
        person.type_key(' ');
        assert!(is_ticked(&person, name));
        for folders in scans_between {
            scan_again(&mut person, folders);
        }
        scan_again(&mut person, list_folders_with_risk(name, Risk::Data));
        assert!(!is_ticked(&person, name));
        let notice = person.read_notice();
        assert!(
            notice.contains("dropped") && notice.contains(name),
            "{notice}"
        );
        person.go_to(name);
        person.type_key(' ');
        scan_again(&mut person, list_folders_with_risk(name, Risk::Data));
        assert!(is_ticked(&person, name), "it was shown as data");
        scan_again(&mut person, list_folders());
        assert!(is_ticked(&person, name), "the risk went down");
    }
}
