use deepwash_core::model::{Filters, Size, Tool};
use ratatui::crossterm::event::KeyCode;

use super::objects::{build_engine, list_objects};
use super::person::Person;
use super::plans::{finish, list_folders};
use super::recorded::compare;
use crate::run::EngineSummary;
use crate::tui::message::{Message, Scanned, Screen};

const NARROW_SIZES: [(u16, u16); 5] = [(60, 16), (60, 18), (89, 16), (90, 16), (100, 20)];
const LONG_PROBLEM: &str = "a problem that needs many words to be told, because it names a place, what stands there, who owns it, what was tried, why it did not work, what stays as it was and what a person can do about it before they try again, with a few more words so that it surely needs more than six lines on a narrow screen, whatever its width may be on this day";

fn build_engines(count: usize) -> Vec<EngineSummary> {
    let names = (0..count).map(|index| format!("engine-{index}"));
    let build = |name: String| EngineSummary {
        address: if name == "engine-0" {
            build_engine(true).address
        } else {
            format!("unix:///run/{name}.sock")
        },
        name,
        ..build_engine(true)
    };
    names.map(build).collect()
}

fn see_everything_above_the_list(engine_count: usize) -> Person {
    let mut scanned = finish(list_objects(), build_engines(engine_count));
    let Scanned { findings, .. } = &mut scanned;
    findings.warnings = vec!["one engine is left out: it does not answer".into()];
    findings.filters = Filters {
        min_size: Some(1),
        older_than: Some(3),
    };
    let mut hidden = list_objects();
    for item in &mut hidden {
        item.id.push_str("-hidden");
        item.size = Size::Unknown;
    }
    findings.plan.hidden = hidden;
    let mut person = Person::open(Screen::Docker);
    person
        .app
        .update(Message::ScanDone(Tool::Docker, Ok(scanned)));
    person.type_key('/');
    person.type_key('e');
    person.press(KeyCode::Enter);
    person
}

fn read_row_at_cursor(person: &Person) -> Option<String> {
    let screen = person.look();
    let row = screen.lines().find(|line| line.contains("›["));
    row.map(Into::into)
}

fn is_covered(person: &Person) -> bool {
    read_row_at_cursor(person).is_none()
}

#[test]
fn the_row_at_the_cursor_is_on_screen_at_every_size_and_below_everything() {
    for engine_count in [1, 2, 3, 4, 9] {
        let mut person = see_everything_above_the_list(engine_count);
        for (width, height) in NARROW_SIZES {
            person.resize(width, height);
            for code in [
                KeyCode::Home,
                KeyCode::Down,
                KeyCode::PageDown,
                KeyCode::End,
            ] {
                person.press(code);
                let screen = person.look();
                assert!(!is_covered(&person), "{width}x{height}\n{screen}");
                let lines = screen.lines();
                let below = lines.skip_while(|line| !line.contains(" / e")).skip(1);
                let rows = below.take_while(|line| !line.contains("────"));
                assert!(rows.count() >= 5, "{width}x{height}\n{screen}");
                for expected in ["engine-0", "1 message", "Hidden by the filters", " / e"] {
                    assert!(screen.contains(expected), "{expected}\n{screen}");
                }
            }
        }
    }
}

#[test]
fn a_long_message_leaves_rows_of_the_list_in_sight() {
    for engine_count in [1, 9] {
        for (width, height) in NARROW_SIZES {
            let mut person = see_everything_above_the_list(engine_count);
            person.resize(width, height);
            person.press(KeyCode::Home);
            person
                .app
                .update(Message::Kept("/x".into(), Err(LONG_PROBLEM.into())));
            let screen = person.look();
            assert!(!is_covered(&person), "{width}x{height}\n{screen}");
            assert!(screen.contains('…'), "{screen}");
        }
    }
}

#[test]
fn space_never_ticks_a_row_that_a_message_covers() {
    let mut covered = 0;
    for key in [' ', 'K'] {
        for steps in 0..list_folders().len() {
            let mut person = Person::see_folders();
            person.resize(60, 16);
            person.press(KeyCode::Home);
            for _ in 0..steps {
                person.press(KeyCode::Down);
            }
            person
                .app
                .update(Message::Kept("/x".into(), Err(LONG_PROBLEM.into())));
            let before = person.list().findings.selection.clone();
            let was_covered = is_covered(&person);
            person.type_key(key);
            let is_changed = person.list().findings.selection != before;
            if was_covered {
                assert!(!is_changed);
                assert!(person.app.notice.is_none() && !is_covered(&person));
                covered += 1;
            }
        }
    }
    assert!(covered > 2, "{covered}");
}

#[test]
fn a_narrow_page_with_everything_above_the_list() {
    let mut person = see_everything_above_the_list(9);
    compare(&mut person, "crowded", (60, 16));
    person
        .app
        .update(Message::Kept("/x".into(), Err(LONG_PROBLEM.into())));
    compare(&mut person, "crowded_message", (60, 16));
}
