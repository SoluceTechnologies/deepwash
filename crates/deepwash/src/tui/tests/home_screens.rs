use deepwash_core::model::{ScanEvent, Tool};
use ratatui::crossterm::event::KeyCode;

use super::grouping::list_containers_of_projects;
use super::journals::{build_history, see_history};
use super::objects::list_objects;
use super::overviewing::{stop_docker, tell_last_time};
use super::person::{Person, choose_theme};
use super::plans::list_folders;
use super::recorded::compare;
use crate::tui::message::{Message, Screen};

const SIZES: [(u16, u16); 4] = [(140, 40), (100, 30), (70, 24), (60, 16)];

fn compare_every_size(mut person: Person, name: &str) {
    for size in SIZES {
        compare(&mut person, name, size);
    }
}

fn see_overview() -> Person {
    let mut person = Person::open(Screen::Overview);
    tell_last_time(&mut person);
    person.finish_scan(Tool::Docker, list_objects());
    person.finish_scan(Tool::Purge, list_folders());
    person
}

#[test]
fn the_overview_while_scanning() {
    let mut person = Person::open(Screen::Overview);
    tell_last_time(&mut person);
    let awaited = "Waiting for the Docker engine 'default' at unix:///var/run/made-up.sock to list what it holds. Measuring its volumes can take minutes.";
    person
        .app
        .update(Message::ScanWaits(Tool::Docker, awaited.into()));
    for item in list_folders() {
        person
            .app
            .update(Message::Scan(Tool::Purge, ScanEvent::Item(item)));
    }
    compare_every_size(person, "overview_scanning");
}

#[test]
fn a_complete_overview() {
    compare_every_size(see_overview(), "overview");
}

#[test]
fn an_overview_without_an_engine() {
    let mut person = see_overview();
    person.type_key('r');
    stop_docker(&mut person);
    person.finish_scan(Tool::Purge, list_folders());
    compare_every_size(person, "overview_docker_down");
}

#[test]
fn an_overview_without_colours_in_ascii() {
    let theme = choose_theme(|clues| {
        clues.is_colour_refused = true;
        clues.character_set = "C".into();
    });
    let mut person = Person::open_with(Screen::Overview, theme);
    tell_last_time(&mut person);
    person.finish_scan(Tool::Purge, list_folders());
    compare(&mut person, "overview_ascii", (100, 30));
    assert!(person.look().is_ascii());
}

#[test]
fn the_list_of_previous_runs() {
    compare_every_size(see_history(build_history()), "history");
}

#[test]
fn one_previous_run() {
    let mut person = see_history(build_history());
    person.press(KeyCode::Enter);
    compare_every_size(person, "history_run");
}

#[test]
fn containers_grouped_by_project() {
    let mut person = Person::see(Tool::Docker, list_containers_of_projects());
    person.type_key('g');
    person.press(KeyCode::Down);
    compare(&mut person, "projects", (100, 30));
}
