use std::time::Duration;

use deepwash_core::exec::Report;
use deepwash_core::model::CacheLimit;
use ratatui::crossterm::event::KeyCode;

use super::person::Person;
use crate::tui::message::{Approved, Effect, Message, Stage};

pub fn confirm(person: &mut Person) -> Vec<Effect> {
    person.press(KeyCode::Enter);
    person.press(KeyCode::Enter);
    assert_eq!(person.app.stage, Stage::Confirm);
    person.press(KeyCode::Enter)
}

pub fn read_approved(effects: &[Effect]) -> &Approved {
    let [Effect::Apply(approved)] = effects else {
        panic!("{effects:?}");
    };
    approved
}

#[test]
fn enter_on_list_opens_review_not_removal() {
    let mut person = Person::see_folders();
    assert!(person.press(KeyCode::Enter).is_empty());
    assert_eq!(person.app.stage, Stage::Review);
}

#[test]
fn removal_effect_needs_the_confirm_stage() {
    let mut person = Person::see_folders();
    for code in [KeyCode::Char('y'), KeyCode::Char(' ')] {
        assert!(person.press(code).is_empty());
    }
    person.type_key(' ');
    assert!(person.press(KeyCode::Enter).is_empty());
    assert!(person.type_key('y').is_empty());
    assert_eq!(person.app.stage, Stage::Review);
    assert!(person.press(KeyCode::Enter).is_empty());
    assert_eq!(person.app.stage, Stage::Confirm);
    let ticked: Vec<String> = person
        .list_ticked()
        .iter()
        .map(|id| id.to_string())
        .collect();
    let effects = person.press(KeyCode::Enter);
    let approved = read_approved(&effects);
    let approved_ids: Vec<&str> = approved
        .findings
        .iterate_ticked()
        .map(|item| item.id.as_str())
        .collect();
    assert_eq!(approved_ids, ticked);
    assert!(!approved.goes_on_without_journal);
    assert_eq!(person.app.stage, Stage::Progress);
}

#[test]
fn data_selection_needs_y_not_enter() {
    let mut person = Person::see_folders();
    person.go_to(".terragrunt-cache");
    person.type_key(' ');
    assert!(confirm(&mut person).is_empty());
    assert_eq!(person.app.stage, Stage::Confirm);
    assert!(person.read_notice().contains("Press y"));
    assert!(person.look().contains("Press y to remove"));
    let effects = person.type_key('y');
    assert_eq!(read_approved(&effects).findings.count_ticked(), 4);
}

#[test]
fn a_held_enter_never_reaches_the_removal() {
    for first_delay in [250, 500, 700, 1_100, 1_900] {
        let mut person = Person::see_folders();
        person.wait(Duration::from_secs(5));
        person.press_now(KeyCode::Enter);
        person.wait(Duration::from_millis(first_delay));
        for _ in 0..600 {
            assert!(person.press_now(KeyCode::Enter).is_empty(), "{first_delay}");
            person.wait(Duration::from_millis(33));
        }
        assert_ne!(person.app.stage, Stage::Progress);
    }
}

#[test]
fn a_page_shown_for_less_than_a_second_accepts_no_step() {
    let soon = Duration::from_millis(700);
    let mut person = Person::see_folders();
    for page in [Stage::Review, Stage::Confirm] {
        person.press(KeyCode::Enter);
        assert_eq!(person.app.stage, page);
        person.wait(soon);
        assert!(person.press_now(KeyCode::Enter).is_empty());
        assert_eq!(person.app.stage, page);
        assert!(person.read_notice().contains("too soon"));
    }
}

#[test]
fn keys_typed_ahead_never_reach_the_removal() {
    let mut person = Person::see_folders();
    person.wait(Duration::from_secs(5));
    for code in [
        KeyCode::Enter,
        KeyCode::Enter,
        KeyCode::Enter,
        KeyCode::Char('y'),
    ] {
        assert!(person.press_now(code).is_empty());
    }
    assert_eq!(person.app.stage, Stage::Review);
    assert!(person.read_notice().is_empty());
    person.press(KeyCode::Enter);
    person.press_now(KeyCode::Enter);
    assert_eq!(person.app.stage, Stage::Confirm);
    assert!(person.read_notice().contains("too soon"));
}

#[test]
fn esc_goes_back_one_page_and_keeps_the_ticks() {
    let mut person = Person::see_folders();
    person.press(KeyCode::Enter);
    person.press(KeyCode::Enter);
    person.press(KeyCode::Esc);
    assert_eq!(person.app.stage, Stage::Review);
    person.press(KeyCode::Esc);
    assert_eq!(person.app.stage, Stage::List);
    assert_eq!(person.list_ticked().len(), 3);
}

#[test]
fn nothing_ticked_opens_no_review() {
    let mut person = Person::see_folders();
    person.type_key('n');
    person.press(KeyCode::Enter);
    assert_eq!(person.app.stage, Stage::List);
    assert!(person.read_notice().contains("Nothing is selected"));
}

#[test]
fn the_approved_cache_row_keeps_the_moment_that_was_shown() {
    let mut person = Person::see_objects();
    let effects = confirm(&mut person);
    let approved = read_approved(&effects);
    let mut limits = approved.findings.iterate_ticked().filter_map(|item| {
        let deepwash_core::model::Target::Docker { cache_limit, .. } = &item.target else {
            return None;
        };
        *cache_limit
    });
    let limit = limits.next().unwrap();
    assert!(matches!(limit, CacheLimit::UnusedSince { moment, .. }
        if moment == super::plans::tell_opening()));
}

#[test]
fn a_small_terminal_accepts_no_step_towards_a_removal() {
    let mut person = Person::see_folders();
    person.press(KeyCode::Enter);
    person.press(KeyCode::Enter);
    person.resize(59, 15);
    assert!(person.press(KeyCode::Enter).is_empty());
    assert!(person.type_key('y').is_empty());
    person.resize(100, 30);
    assert_eq!(person.app.stage, Stage::Confirm);
    assert!(matches!(
        person.press(KeyCode::Enter)[..],
        [Effect::Apply(_)]
    ));
}

#[test]
fn the_total_of_a_tool_is_not_shown_beside_its_result() {
    let mut person = Person::see_folders();
    let list_sidebar = |person: &Person| -> String {
        let screen = person.look();
        let lines = screen.lines().filter_map(|line| line.split('│').next());
        lines.collect()
    };
    assert!(list_sidebar(&person).contains("2.2 GB"));
    confirm(&mut person);
    assert!(list_sidebar(&person).contains("removing"));
    assert!(!list_sidebar(&person).contains("2.2 GB"));
    person.app.update(Message::Applied(Ok(Report::default())));
    assert_eq!(person.app.stage, Stage::Result);
    assert!(
        !list_sidebar(&person).contains("2.2 GB"),
        "{}",
        person.look()
    );
}
