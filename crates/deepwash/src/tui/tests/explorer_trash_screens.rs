use std::path::Path;

use deepwash_core::exec::ApplyEvent;
use deepwash_core::journal::Outcome;
use ratatui::crossterm::event::KeyCode;

use super::explorations::{ROOT, go_to, judge, read_question, see_home, select, tell};
use super::explorer_after_the_trash::{confirm, finish};
use super::person::Person;
use super::recorded::compare;
use crate::commands::Allowed;
use crate::tui::explorer::ExplorerNews;
use crate::tui::message::Message;

const SIZES: [(u16, u16); 4] = [(140, 40), (100, 30), (70, 24), (60, 16)];

fn compare_every_size(person: &mut Person, name: &str) {
    for size in SIZES {
        compare(person, name, size);
    }
    person.resize(100, 30);
}

fn see_two_marks() -> Person {
    let mut person = see_home();
    go_to(&mut person, "Music");
    select(&mut person);
    go_to(&mut person, "old-laptop.img");
    let mark = Box::new(read_question(&person.type_key(' ')));
    let answer = Ok(Allowed {
        holds_a_repository: true,
    });
    tell(&mut person, ExplorerNews::Judged { mark, answer });
    person
}

#[test]
fn what_is_selected_what_is_checked_and_what_was_refused() {
    let mut person = see_two_marks();
    go_to(&mut person, "Projects");
    person.type_key(' ');
    go_to(&mut person, "Documents");
    let mark = read_question(&person.type_key(' '));
    let refusal = "this is '/home/zoe/Documents', which Deepwash never removes. If it must go, use your file manager for it";
    judge(&mut person, mark, Some(refusal));
    person.press(KeyCode::Up);
    person.press(KeyCode::Down);
    compare_every_size(&mut person, "explorer_checked");
}

#[test]
fn the_pages_from_the_review_to_the_result() {
    let mut person = see_two_marks();
    person.type_key('d');
    compare_every_size(&mut person, "explorer_review");
    person.press(KeyCode::Enter);
    compare_every_size(&mut person, "explorer_confirm");
    person.press(KeyCode::Esc);
    person.press(KeyCode::Esc);
    confirm(&mut person);
    let id = Path::new(ROOT).join("Music").to_str().unwrap().to_string();
    person.app.update(Message::Apply(ApplyEvent::GateOpened));
    person.app.update(Message::Apply(ApplyEvent::Started(id)));
    compare_every_size(&mut person, "explorer_moving");
    let changed = "'old-laptop.img' was left alone: it changed since you saw it. Read the folders again, and look at it";
    let outcomes = [
        ("Music", Outcome::Trashed),
        ("old-laptop.img", Outcome::Skipped(changed.into())),
    ];
    finish(&mut person, &outcomes);
    compare_every_size(&mut person, "explorer_result");
}
