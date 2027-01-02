use std::time::Duration;

use deepwash_core::exec::ApplyEvent;
use deepwash_core::model::{ScanEvent, Tool};
use ratatui::crossterm::event::KeyCode;

use super::application_samples::{
    VIDEO, VIDEO_CACHE, VIDEO_DATA, choose_some, list_applications, list_shown, see_applications,
    select,
};
use super::person::Person;
use super::plans::finish;
use crate::run::is_an_application;
use crate::tui::message::{Effect, Message, Screen, Stage};

#[test]
fn nothing_is_selected_and_select_all_does_nothing_and_says_why() {
    let mut person = see_applications();
    assert_eq!(person.list().ticks.count(), 0);
    person.type_key('a');
    assert_eq!(person.list().ticks.count(), 0);
    assert!(
        person
            .read_notice()
            .contains("choose each application yourself")
    );
    person.press(KeyCode::Enter);
    assert_eq!(person.app.stage, Stage::List);
    person.type_key('g');
    assert!(person.read_notice().contains("one list"));
    person.type_key('K');
    assert!(
        person
            .read_notice()
            .contains("nothing goes that you did not select")
    );
}

#[test]
fn a_leftover_goes_only_with_its_application() {
    let mut person = see_applications();
    select(&mut person, &[VIDEO_CACHE]);
    assert_eq!(person.list().ticks.count(), 0);
    assert!(person.read_notice().contains("before Video Studio"));
    select(&mut person, &[VIDEO, VIDEO_CACHE]);
    assert_eq!(person.list().ticks.count(), 2);
    select(&mut person, &[VIDEO]);
    assert_eq!(person.list().ticks.count(), 0);
}

#[test]
fn sorting_and_filtering_keep_leftovers_below_their_application() {
    let mut person = see_applications();
    let by_size = [
        "Video Studio",
        "Cache of Video Studio",
        "Data of Video Studio",
        "Office Suite",
        "Photo Desk",
        "Notes",
        "Chat",
        "Files",
        "org.acme.OldPaint",
    ];
    assert_eq!(list_shown(&person), by_size);
    person.type_key('s');
    assert!(person.read_notice().contains("by name"));
    let by_name = [
        "Notes",
        "Office Suite",
        "Photo Desk",
        "Video Studio",
        "Cache of Video Studio",
        "Data of Video Studio",
        "Chat",
        "Files",
        "org.acme.OldPaint",
    ];
    assert_eq!(list_shown(&person), by_name);
    person.type_key('s');
    assert_eq!(list_shown(&person), by_size);
    person.type_key('/');
    for letter in "cache".chars() {
        person.type_key(letter);
    }
    person.press(KeyCode::Enter);
    assert_eq!(
        list_shown(&person),
        ["Video Studio", "Cache of Video Studio"]
    );
}

#[test]
fn the_overview_asks_nothing_about_applications_and_their_page_does() {
    let mut person = Person::open(Screen::Overview);
    let effects = person.type_key('r');
    let scans_applications = |effect: &Effect| matches!(effect, Effect::StartScan(Tool::Uninstall));
    assert!(!effects.iter().any(scans_applications));
    let effects = person.open_page(Screen::Uninstall);
    assert!(effects.iter().any(scans_applications));
}

#[test]
fn data_is_chosen_together_with_the_cache_inside_it() {
    let mut person = see_applications();
    select(&mut person, &[VIDEO, VIDEO_DATA]);
    assert_eq!(person.list_ticked().len(), 3);
    assert!(person.read_notice().contains("Selected 1 other item too"));
    select(&mut person, &[VIDEO_CACHE]);
    assert_eq!(person.list_ticked(), [VIDEO]);
    let mut person = see_applications();
    select(&mut person, &[VIDEO_DATA]);
    assert!(person.list_ticked().is_empty());
    assert!(person.read_notice().contains("before Video Studio"));
}

#[test]
fn the_cursor_stays_on_its_application_when_the_scan_ends() {
    let mut person = Person::open(Screen::Uninstall);
    let applications = list_applications();
    let arriving = applications
        .iter()
        .rev()
        .filter(|one| is_an_application(one));
    for item in arriving {
        let event = ScanEvent::Seen(item.clone());
        person.app.update(Message::Scan(Tool::Uninstall, event));
    }
    person.press(KeyCode::Down);
    person.press(KeyCode::Down);
    let chosen = person.name_item_at_cursor().to_string();
    assert_eq!(chosen, "application:apt:notes");
    let done = Ok(finish(applications, Vec::new()));
    person.app.update(Message::ScanDone(Tool::Uninstall, done));
    assert_eq!(person.name_item_at_cursor(), chosen);
}

#[test]
fn a_slow_removal_says_what_it_does_and_the_second_look_is_named() {
    let mut person = choose_some();
    person.press(KeyCode::Enter);
    person.type_key('y');
    person.app.update(Message::Apply(ApplyEvent::GateOpened));
    let started = ApplyEvent::Started(VIDEO.into());
    person.app.update(Message::Apply(started));
    person.wait(Duration::from_secs(3));
    let screen = person.look();
    let words: Vec<&str> = screen.split_whitespace().collect();
    assert!(
        words.join(" ").contains("asking once more what goes"),
        "{screen}"
    );
    for id in person
        .list_ticked()
        .iter()
        .map(ToString::to_string)
        .collect::<Vec<_>>()
    {
        person.app.update(Message::Apply(ApplyEvent::Finished {
            id,
            outcome: deepwash_core::journal::Outcome::Removed,
            freed: deepwash_core::model::Size::Unknown,
        }));
    }
    person.wait(Duration::from_secs(3));
    let screen = person.look();
    assert!(
        screen.contains("Looking at what is still there."),
        "{screen}"
    );
}

#[test]
fn what_a_gone_application_left_is_chosen_alone_and_confirmed_with_y() {
    let mut person = see_applications();
    let place = "/home/zoe/.var/app/org.acme.OldPaint";
    select(&mut person, &[place]);
    assert_eq!(person.list_ticked(), [place]);
    person.press(KeyCode::Enter);
    person.press(KeyCode::Enter);
    let question = person.look();
    assert!(question.contains("1 item"), "{question}");
    assert!(
        question.contains("Press y to move to the Trash"),
        "{question}"
    );
    assert!(person.press(KeyCode::Enter).is_empty());
    let effects = person.type_key('y');
    assert!(matches!(effects[..], [Effect::Apply(_)]));
}
