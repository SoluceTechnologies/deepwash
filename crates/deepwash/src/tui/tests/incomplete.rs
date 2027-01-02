use deepwash_core::model::{Size, Tool};
use ratatui::crossterm::event::KeyCode;

use super::person::Person;
use super::plans::list_folders;
use crate::run::Findings;
use crate::tui::message::{Message, Scanned, Screen};

const UNREADABLE: &str = "2 folders could not be read, such as '/srv/data'";
const LEFT_OUT: &str = "one engine is left out: Podman does not run";

fn see(change: impl FnOnce(&mut Findings)) -> Person {
    let mut findings = Findings::default();
    findings.plan.items = list_folders();
    change(&mut findings);
    let mut person = Person::open(Screen::Overview);
    let scanned = Scanned::from(findings);
    person
        .app
        .update(Message::ScanDone(Tool::Purge, Ok(scanned)));
    person.press(KeyCode::Down);
    person
}

#[test]
fn a_total_that_misses_something_is_a_lower_bound() {
    let exact = |findings: &mut Findings| {
        for item in &mut findings.plan.items {
            item.size = Size::Exact(5);
        }
    };
    let whole = see(exact);
    let size = whole.app.list_of(Tool::Purge).could_be_freed.size;
    assert_eq!(size, Size::Exact(30));
    let partial = see(|findings| {
        exact(findings);
        findings.plan.is_incomplete = true;
        findings.plan.notes = vec![UNREADABLE.into()];
    });
    let size = partial.app.list_of(Tool::Purge).could_be_freed.size;
    assert_eq!(size, Size::AtLeast(30));
    let last = partial.app.overview.find_last_total(Tool::Purge).unwrap();
    assert_eq!(last.size, Size::AtLeast(30));
}

#[test]
fn the_overview_counts_the_messages_and_m_shows_them_all() {
    let mut person = see(|findings| {
        findings.warnings = vec![LEFT_OUT.into(), "'kepe' is not a setting".into()];
        findings.plan.notes = vec![UNREADABLE.into()];
    });
    for size in [(140, 40), (60, 16)] {
        person.resize(size.0, size.1);
        let screen = person.look();
        assert!(
            screen.contains("! Purge: 3 messages, m to read: one engine"),
            "{screen}"
        );
    }
    person.type_key('m');
    let screen = person.look();
    for expected in [LEFT_OUT, "'kepe' is not a setting", UNREADABLE] {
        assert!(screen.contains(&format!("Purge: {expected}")), "{screen}");
    }
    person.press(KeyCode::Esc);
    assert!(person.look().contains("could be freed"));
}

#[test]
fn a_folder_of_another_account_is_told_quietly_and_nothing_found_is_zero() {
    let mut person = see(|findings| {
        findings.plan.items.clear();
        findings.plan.is_incomplete = true;
        findings.plan.notes = vec![UNREADABLE.into()];
    });
    let screen = person.look();
    assert!(
        screen.contains(" Purge: 1 message, m to read: 2 folders"),
        "{screen}"
    );
    assert!(!screen.contains("! Purge"), "{screen}");
    assert!(!screen.contains("unknown"), "{screen}");
    person.open_page(Screen::Purge);
    let screen = person.look();
    assert!(!screen.contains("! 1 message"), "{screen}");
}
