use ratatui::crossterm::event::KeyCode;

use super::person::{Person, choose_theme};
use super::recorded::compare;
use super::samples::{
    describe_computer_that_tells_little, describe_first_second, describe_full_computer,
    describe_laptop, see_state, see_state_as,
};
use crate::tui::message::Screen;

const SIZES: [(u16, u16); 4] = [(140, 40), (100, 30), (70, 24), (60, 16)];

fn compare_every_size(mut person: Person, name: &str) {
    for size in SIZES {
        compare(&mut person, name, size);
    }
}

#[test]
fn the_state_of_a_laptop() {
    compare_every_size(see_state(describe_laptop()), "status");
}

#[test]
fn the_state_in_the_first_second() {
    compare_every_size(see_state(describe_first_second()), "status_first");
}

#[test]
fn the_state_of_a_computer_that_tells_little() {
    let person = see_state(describe_computer_that_tells_little());
    compare_every_size(person, "status_little");
}

#[test]
fn the_state_of_a_computer_with_a_full_disk() {
    compare_every_size(see_state(describe_full_computer()), "status_full");
}

#[test]
fn the_details_of_a_state() {
    let mut person = see_state(describe_full_computer());
    person.press(KeyCode::Right);
    compare(&mut person, "status_details", (100, 30));
}

#[test]
fn a_state_without_colours_in_ascii() {
    let theme = choose_theme(|clues| {
        clues.is_colour_refused = true;
        clues.character_set = "C".into();
    });
    let person = Person::open_with(Screen::Status, theme);
    let mut person = see_state_as(person, describe_full_computer());
    compare(&mut person, "status_ascii", (100, 30));
    assert!(person.look().is_ascii());
}
