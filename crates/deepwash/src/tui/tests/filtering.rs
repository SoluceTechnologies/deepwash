use deepwash_core::model::{Item, Selection, Ticks, Tool};
use ratatui::crossterm::event::KeyCode;

use super::objects::{build_engine, list_objects};
use super::person::Person;
use super::plans::{finish, list_folders};
use crate::tui::message::{Message, Scanned, Screen};

fn filter(person: &mut Person, text: &str) {
    person.type_key('/');
    for letter in text.chars() {
        person.type_key(letter);
    }
    person.press(KeyCode::Enter);
}

#[test]
fn filter_keeps_hidden_items_ticked_and_says_so() {
    let mut person = Person::see_folders();
    let before = person.list_ticked().len();
    filter(&mut person, "GAME");
    assert_eq!(person.list().view.iterate_positions().count(), 2);
    assert_eq!(person.list_ticked().len(), before);
    let screen = person.look();
    assert!(screen.contains("2 of 7 shown"), "{screen}");
    assert!(
        screen.contains("2 items hidden and still selected"),
        "{screen}"
    );
    person.press(KeyCode::Esc);
    assert_eq!(person.list().view.iterate_positions().count(), 7);
}

#[test]
fn all_and_none_change_only_what_the_filter_shows() {
    let mut person = Person::see_folders();
    filter(&mut person, "game");
    person.type_key('n');
    assert_eq!(person.list_ticked().len(), 2);
    filter(&mut person, "");
    person.press(KeyCode::Esc);
    filter(&mut person, "shop-api");
    person.type_key('a');
    assert_eq!(person.list_ticked().len(), 3);
}

#[test]
fn letters_typed_in_the_filter_are_not_commands() {
    let mut person = Person::see_folders();
    person.type_key('/');
    for letter in "nqaK y?".chars() {
        assert!(person.type_key(letter).is_empty());
    }
    assert_eq!(person.list().view.filter, "nqaK y?");
    assert_eq!(person.list_ticked().len(), 3);
    person.press(KeyCode::Backspace);
    assert_eq!(person.list().view.filter, "nqaK y");
    assert!(person.look().contains("Nothing matches the filter"));
    person.press(KeyCode::Esc);
    assert!(person.list().view.filter.is_empty());
    assert!(!person.list().view.is_typing_filter);
}

#[test]
fn pasted_text_only_goes_into_the_filter() {
    let mut person = Person::see_folders();
    assert!(
        person
            .app
            .update(Message::Paste("n\ny\n".into()))
            .is_empty()
    );
    assert_eq!(person.list_ticked().len(), 3);
    person.type_key('/');
    person.app.update(Message::Paste("shop\n".into()));
    assert_eq!(person.list().view.filter, "shop");
}

#[test]
fn items_left_out_by_the_filters_of_the_command_are_counted_on_the_page() {
    let mut person = Person::see_folders();
    person.type_key('r');
    let mut scanned = finish(list_folders(), Vec::new());
    let hides_small = |item: &Item| item.size.known_bytes() < 500_000_000;
    scanned.findings.plan.hide_items(hides_small);
    let mut all_hidden = finish(list_folders(), Vec::new());
    all_hidden.findings.plan.hide_items(|_| true);
    for (mut scanned, expected) in [
        (scanned, "Hidden by the filters: 4 items"),
        (all_hidden, "Nothing here passes the filters"),
    ] {
        let Scanned {
            findings, ticks, ..
        } = &mut scanned;
        findings.selection = Selection::preselected(&findings.plan);
        *ticks = Ticks::read(&findings.plan, &findings.selection);
        person
            .app
            .update(Message::ScanDone(Tool::Purge, Ok(scanned)));
        assert!(person.look().contains(expected), "{}", person.look());
        person.type_key('r');
    }
}

#[test]
fn what_the_filters_hide_is_said_once_and_in_full() {
    let mut person = Person::open(Screen::Docker);
    let mut scanned = finish(list_objects(), vec![build_engine(true)]);
    scanned.findings.filters.older_than = Some(30);
    scanned.findings.plan.hide_items(|_| true);
    scanned.findings.selection = Selection::default();
    scanned.ticks = Ticks::read(&scanned.findings.plan, &scanned.findings.selection);
    person
        .app
        .update(Message::ScanDone(Tool::Docker, Ok(scanned)));
    for width in [60, 70, 100, 140] {
        person.resize(width, 24);
        let screen = person.look();
        assert_eq!(
            screen.matches("Hidden by the filters").count(),
            1,
            "{screen}"
        );
        assert!(!screen.contains("m to read"), "{screen}");
        let words = screen
            .lines()
            .map(|line| line.rsplit('│').next().unwrap().trim());
        let words = words.collect::<Vec<_>>().join(" ");
        let reason = "because the engine does not say when they were last used";
        assert!(words.contains(reason), "{width} {screen}");
    }
}
