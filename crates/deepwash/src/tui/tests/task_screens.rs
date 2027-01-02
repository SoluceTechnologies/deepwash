use deepwash_core::model::{ScanEvent, Tool};
use ratatui::crossterm::event::KeyCode;

use super::person::Person;
use super::recorded::compare;
use super::task_items::{list_reports, list_tasks, see_the_tasks};
use crate::tui::message::{Message, Screen};

const SIZES: [(u16, u16); 4] = [(140, 40), (100, 30), (70, 24), (60, 16)];

pub fn compare_every_size(mut person: Person, name: &str) {
    for size in SIZES {
        compare(&mut person, name, size);
    }
}

#[test]
fn a_list_of_tasks() {
    compare_every_size(see_the_tasks(), "tasks");
}

#[test]
fn a_list_of_tasks_while_checking() {
    let mut person = Person::open(Screen::Optimize);
    for item in [&list_reports()[0], &list_tasks()[0]] {
        let event = ScanEvent::Item(item.clone());
        person.app.update(Message::Scan(Tool::Optimize, event));
    }
    let awaited = "Some checks have not answered yet. Each of them has 10 seconds.";
    let waits = Message::ScanWaits(Tool::Optimize, awaited.into());
    person.app.update(waits);
    compare_every_size(person, "tasks_checking");
}

#[test]
fn the_details_of_a_report() {
    let mut person = see_the_tasks();
    person.go_to("failed-services");
    person.press(KeyCode::Right);
    compare_every_size(person, "task_details");
}
