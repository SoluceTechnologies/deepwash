use std::time::Duration;

use deepwash_core::exec::{ApplyEvent, Report};
use deepwash_core::journal::Outcome;
use deepwash_core::model::Size;
use ratatui::crossterm::event::KeyCode;

use super::person::Person;
use super::removing::{confirm, read_approved};
use crate::exit::{Exit, Failure};
use crate::tui::message::{Effect, Message, NotStarted, Stage};

fn end(person: &mut Person, id: &str, outcome: Outcome) {
    let id = id.to_string();
    person
        .app
        .update(Message::Apply(ApplyEvent::Started(id.clone())));
    person.app.update(Message::Apply(ApplyEvent::Finished {
        id,
        outcome,
        freed: Size::Exact(7),
    }));
}

#[test]
fn quit_during_removal_cancels_first() {
    for code in [KeyCode::Char('q'), KeyCode::Esc] {
        let mut person = Person::see_folders();
        confirm(&mut person);
        assert!(matches!(person.press(code)[..], [Effect::CancelApply]));
        assert!(person.press(code).is_empty());
        assert!(person.look().contains("Ctrl-C leaves at once"));
        assert!(matches!(person.interrupt()[..], [Effect::LeaveAtOnce]));
    }
}

#[test]
fn ctrl_c_cancels_a_removal_then_leaves_and_quits_elsewhere() {
    let mut person = Person::see_folders();
    confirm(&mut person);
    assert!(matches!(person.interrupt()[..], [Effect::CancelApply]));
    assert!(matches!(person.interrupt()[..], [Effect::LeaveAtOnce]));
    let mut elsewhere = Person::see_folders();
    assert!(matches!(elsewhere.interrupt()[..], [Effect::Quit]));
    assert_eq!(elsewhere.app.conclude(), Exit::Cancelled);
}

#[test]
fn the_result_says_what_went_what_stayed_and_why() {
    let mut person = Person::see_folders();
    let ids: Vec<String> = person
        .list_ticked()
        .iter()
        .map(|id| id.to_string())
        .collect();
    confirm(&mut person);
    end(&mut person, &ids[0], Outcome::Removed);
    end(
        &mut person,
        &ids[1],
        Outcome::Skipped("a program runs there".into()),
    );
    end(
        &mut person,
        &ids[2],
        Outcome::Failed("the disk said no".into()),
    );
    let report = Report {
        removed: 1,
        skipped: 1,
        failed: 1,
        freed: Size::Exact(7),
        ..Report::default()
    };
    person.app.update(Message::Applied(Ok(report)));
    assert_eq!(person.app.stage, Stage::Result);
    let screen = person.look();
    for expected in [
        "Removed 1 item, 7 B. Skipped: 1. Failed: 1.",
        "a program runs there",
        "the disk said no",
    ] {
        assert!(screen.contains(expected), "{screen}");
    }
    assert_eq!(person.app.conclude(), Exit::SomeFailed);
    assert!(person.app.list_farewells()[0].starts_with("Removed 1 item"));
    let effects = person.press(KeyCode::Enter);
    assert!(matches!(effects[..], [Effect::StartScan(_)]));
    assert_eq!(person.app.stage, Stage::List);
}

#[test]
fn a_journal_that_cannot_be_written_asks_again() {
    let mut person = Person::see_folders();
    confirm(&mut person);
    let problem = NotStarted::WouldNotBeWrittenDown("the disk is full".into());
    assert!(person.app.update(Message::Applied(Err(problem))).is_empty());
    assert_eq!(person.app.stage, Stage::Confirm);
    let screen = person.look();
    assert!(screen.contains("will not be written down"), "{screen}");
    assert!(person.press_now(KeyCode::Enter).is_empty());
    let effects = person.press(KeyCode::Enter);
    assert!(read_approved(&effects).goes_on_without_journal);
}

#[test]
fn going_back_from_the_question_about_the_journal_takes_its_answer_back() {
    let mut person = Person::see_folders();
    confirm(&mut person);
    let problem = NotStarted::WouldNotBeWrittenDown("the disk is full".into());
    person.app.update(Message::Applied(Err(problem)));
    person.press(KeyCode::Esc);
    person.press(KeyCode::Enter);
    assert!(!person.look().contains("will not be written down"));
    let effects = person.press(KeyCode::Enter);
    assert!(!read_approved(&effects).goes_on_without_journal);
}

#[test]
fn a_refused_removal_says_that_nothing_went() {
    let mut person = Person::see_folders();
    confirm(&mut person);
    let failure = Failure::refused("another run is at work");
    person
        .app
        .update(Message::Applied(Err(NotStarted::Refused(failure))));
    let screen = person.look();
    assert!(screen.contains("another run is at work"), "{screen}");
    assert!(screen.contains("Nothing was removed."), "{screen}");
    assert_eq!(person.app.conclude(), Exit::Refused);
}

#[test]
fn a_slow_engine_is_named_as_what_is_awaited() {
    let mut person = Person::see_objects();
    confirm(&mut person);
    person.app.update(Message::Apply(ApplyEvent::GateOpened));
    person.wait(Duration::from_secs(5));
    let screen = person.look();
    assert!(
        screen.contains("asking again what the containers use"),
        "{screen}"
    );
    let id = person.list_ticked()[0].to_string();
    person.app.update(Message::Apply(ApplyEvent::Started(id)));
    assert!(!person.look().contains("Waiting for the engine"));
    person.wait(Duration::from_secs(5));
    let screen = person.look();
    assert!(screen.contains("still removing shop-web-1"), "{screen}");
    assert!(screen.contains("30 minutes"), "{screen}");
}

#[test]
fn a_gate_that_opens_slowly_is_named_as_what_is_awaited() {
    for see in [Person::see_objects, Person::see_folders] {
        let mut person = see();
        confirm(&mut person);
        assert!(!person.look().contains("protected folders of your home"));
        person.wait(Duration::from_secs(5));
        let screen = person.look();
        assert!(
            screen.contains("Waiting for the protected folders"),
            "{screen}"
        );
        assert!(screen.contains("unmount it"), "{screen}");
        person.app.update(Message::Apply(ApplyEvent::GateOpened));
        person.wait(Duration::from_secs(5));
        assert!(!person.look().contains("protected folders of your home"));
    }
}

#[test]
fn a_removal_can_be_stopped_on_a_machine_that_stands_still_again_and_again() {
    for code in [KeyCode::Esc, KeyCode::Char('q')] {
        let mut person = Person::see_folders();
        confirm(&mut person);
        person.stand_still(Duration::from_millis(600));
        let effects = person.press_now(code);
        assert!(matches!(effects[..], [Effect::CancelApply]), "{effects:?}");
        person.stand_still(Duration::from_millis(600));
        assert!(person.press_now(code).is_empty());
        person.stand_still(Duration::from_millis(600));
        assert!(matches!(person.interrupt()[..], [Effect::LeaveAtOnce]));
    }
}
