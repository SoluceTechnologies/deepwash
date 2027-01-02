use std::path::PathBuf;

use deepwash_core::model::{Item, Size, State, Target, Tool};
use ratatui::crossterm::event::KeyCode;

use super::explorations::{
    MB, READ, ROOT, answer, build_entry, go_to, read_question, refresh, see_home,
};
use super::person::Person;
use super::plans::build_folder;
use crate::tui::message::Screen;

fn offer(folder: &str, state: State) -> Item {
    let names = folder.split('/');
    let place = names.fold(PathBuf::from(ROOT), |place, name| place.join(name));
    let mut item = build_folder("app", folder, "build", Size::Exact(700 * MB), 30);
    item.id = place.to_str().unwrap().into();
    item.state = state;
    if let Target::Path { path, .. } = &mut item.target {
        *path = place;
    }
    item
}

fn scan(person: &mut Person, tool: Tool, item: Item) {
    person.open_page(Screen::of(tool).unwrap());
    if !person.list().is_scanning() {
        person.type_key('r');
    }
    person.finish_scan(tool, vec![item]);
    person.open_page(Screen::Analyze);
}

fn find_row(person: &Person, name: &str) -> String {
    let screen = person.look();
    let row = screen.lines().find(|line| line.contains(name));
    row.unwrap_or_else(|| panic!("{name}\n{screen}")).into()
}

#[test]
fn a_folder_that_purge_offers_says_so() {
    let mut person = see_home();
    scan(
        &mut person,
        Tool::Purge,
        offer("Projects", State::Available),
    );
    assert!(find_row(&person, " Projects/").contains("in Purge  today"));
    assert!(!find_row(&person, " Videos/").contains("in Purge"));
    go_to(&mut person, "Projects");
    let sentence = "It is also in the list of Purge: 4 opens it.";
    assert!(person.look().contains(sentence), "{}", person.look());
    person.type_key('4');
    assert_eq!(person.app.screen, Screen::Purge);
}

#[test]
fn a_file_that_installer_offers_says_so() {
    let mut person = see_home();
    let installer = offer("notes.txt", State::Available);
    scan(&mut person, Tool::Installer, installer);
    assert!(find_row(&person, " notes.txt").contains("in Installer"));
    go_to(&mut person, "notes.txt");
    let sentence = "It is also in the list of Installer: 5 opens it.";
    assert!(person.look().contains(sentence), "{}", person.look());
}

#[test]
fn what_is_inside_an_offered_folder_names_it() {
    let mut person = see_home();
    scan(
        &mut person,
        Tool::Clean,
        offer("Projects/app", State::Available),
    );
    go_to(&mut person, "Projects");
    assert!(!find_row(&person, " Projects/").contains("in Clean"));
    for inside in ["app", "debug"] {
        let effects = person.press(KeyCode::Enter);
        let entries = vec![build_entry(inside, READ, Size::Exact(MB), 1)];
        answer(&mut person, &effects, Size::Exact(MB), entries);
        let row = find_row(&person, &format!(" {inside}/"));
        assert!(row.contains("in Clean"), "{row}");
    }
    let expected = "It is inside '~/Projects/app', which is in the list of Clean: 2";
    assert!(person.look().contains(expected), "{}", person.look());
}

#[test]
fn only_what_is_offered_now_has_a_hint_and_a_hint_selects_nothing() {
    let mut person = see_home();
    assert!(!person.look().contains("in Purge"));
    let kept = State::Protected("it is in your keep list".into());
    scan(&mut person, Tool::Purge, offer("Projects", kept));
    assert!(!person.look().contains("in Purge"));
    scan(
        &mut person,
        Tool::Purge,
        offer("Projects", State::Available),
    );
    assert!(person.look().contains("in Purge"));
    assert_eq!(person.app.explorer.marks.count(), 0);
    go_to(&mut person, "Projects");
    read_question(&person.type_key(' '));
    person.open_page(Screen::Purge);
    person.type_key('r');
    person.open_page(Screen::Analyze);
    assert!(!person.look().contains("in Purge"));
}

#[test]
fn a_hint_keeps_the_name_readable_at_every_size() {
    let mut person = see_home();
    let name = "a-very-long-name-of-a-folder-that-nobody-would-type-twice-but-somebody-did";
    refresh(
        &mut person,
        vec![build_entry(name, READ, Size::Exact(MB), 400)],
    );
    scan(&mut person, Tool::Purge, offer(name, State::Available));
    for (width, height) in [(140, 40), (100, 30), (70, 24), (60, 16)] {
        person.resize(width, height);
        let row = find_row(&person, "a-very");
        assert!(row.contains("in Purge") && row.contains("did/"), "{row}");
    }
}
