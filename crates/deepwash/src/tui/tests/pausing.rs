use std::time::Duration;

use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

use super::person::Person;
use crate::tui::message::{Effect, Message, Stage};

const A_STOP: Duration = Duration::from_secs(20);

fn reach_the_question() -> Person {
    let mut person = Person::see_folders();
    person.press(KeyCode::Enter);
    person.press(KeyCode::Enter);
    assert_eq!(person.app.stage, Stage::Confirm);
    person
}

#[test]
fn keys_typed_while_the_program_stood_still_do_nothing() {
    let mut person = Person::see_folders();
    person.press(KeyCode::Enter);
    person.wait(Duration::from_secs(2));
    person.stand_still(A_STOP);
    for code in [KeyCode::Enter, KeyCode::Char('y'), KeyCode::Char('y')] {
        assert!(person.press_now(code).is_empty());
        person.wait(Duration::from_millis(20));
    }
    assert_eq!(person.app.stage, Stage::Review);

    let mut person = reach_the_question();
    person.wait(Duration::from_secs(2));
    person.stand_still(A_STOP);
    assert!(person.press_now(KeyCode::Char('y')).is_empty());
    assert_eq!(person.app.stage, Stage::Confirm);
    person.wait(Duration::from_millis(600));
    assert!(person.press_now(KeyCode::Char('y')).is_empty());
    assert!(matches!(person.type_key('y')[..], [Effect::Apply(_)]));
}

#[test]
fn a_list_is_not_changed_by_keys_typed_while_the_program_stood_still() {
    let mut person = Person::see_folders();
    person.stand_still(A_STOP);
    for code in [KeyCode::Char('n'), KeyCode::Enter, KeyCode::Char('q')] {
        assert!(person.press_now(code).is_empty());
    }
    assert_eq!(person.list_ticked().len(), 3);
    assert_eq!(person.app.stage, Stage::List);
    person.stand_still(A_STOP);
    assert!(matches!(person.interrupt()[..], [Effect::Quit]));
}

#[test]
fn a_page_that_was_not_drawn_accepts_no_step() {
    let mut person = reach_the_question();
    let mut wait_without_seeing = |time: Duration| {
        for _ in 0..time.as_millis() / 50 {
            person.now += Duration::from_millis(50);
            person.app.update(Message::Tick(person.now));
        }
        person.press_now(KeyCode::Char('y')).is_empty()
    };
    assert!(wait_without_seeing(Duration::from_secs(5)));
    assert!(matches!(person.type_key('y')[..], [Effect::Apply(_)]));
}

#[test]
fn a_key_counts_from_the_moment_it_was_read() {
    let mut person = reach_the_question();
    person.show();
    let read_at = person.now + Duration::from_millis(400);
    person.wait(Duration::from_secs(4));
    let key = KeyEvent::new(KeyCode::Char('y'), KeyModifiers::NONE);
    assert!(person.app.update(Message::Key(key, read_at)).is_empty());
    assert_eq!(person.app.stage, Stage::Confirm);
}

#[test]
fn a_page_seen_again_starts_its_second_again() {
    let mut behind_the_help = reach_the_question();
    behind_the_help.type_key('?');
    behind_the_help.type_key('y');
    assert!(behind_the_help.app.overlay.is_none());
    behind_the_help.wait(Duration::from_millis(400));
    assert!(behind_the_help.press_now(KeyCode::Char('y')).is_empty());
    assert!(matches!(
        behind_the_help.type_key('y')[..],
        [Effect::Apply(_)]
    ));

    let mut enlarged = reach_the_question();
    enlarged.resize(40, 10);
    enlarged.wait(Duration::from_secs(5));
    enlarged.resize(100, 30);
    enlarged.wait(Duration::from_millis(400));
    assert!(enlarged.press_now(KeyCode::Char('y')).is_empty());
}

#[test]
fn keys_that_are_left_out_are_mentioned() {
    let mut list = Person::see_folders();
    let mut review = Person::see_folders();
    review.press(KeyCode::Enter);
    for person in [&mut list, &mut review, &mut reach_the_question()] {
        person.stand_still(A_STOP);
        assert!(person.press_now(KeyCode::Enter).is_empty());
        assert!(person.look().contains("stood still"), "{}", person.look());
        person.press(KeyCode::Down);
        assert!(!person.look().contains("stood still"));
    }
}

#[test]
fn a_problem_that_was_not_read_stays_after_a_stop() {
    let mut person = Person::see_folders();
    person
        .app
        .update(Message::Kept("/x".into(), Err("the disk is full".into())));
    person.stand_still(A_STOP);
    for _ in 0..2 {
        assert!(person.press_now(KeyCode::Down).is_empty());
        assert!(person.read_notice().contains("the disk is full"));
    }
    person.press(KeyCode::Down);
    person.stand_still(A_STOP);
    person.press_now(KeyCode::Down);
    assert!(person.read_notice().contains("stood still"));
}
