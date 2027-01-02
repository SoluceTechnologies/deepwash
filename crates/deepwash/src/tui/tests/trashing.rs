use deepwash_core::exec::Report;
use deepwash_core::model::{Item, Method, Risk, Size, Target, Tool};
use ratatui::crossterm::event::KeyCode;

use super::person::Person;
use super::plans::{build_folder, leave_unticked};
use crate::tui::message::{Effect, Message};

const WHEN_IT_IS_FREE: &str =
    "What goes to the Trash frees its space only when the Trash is emptied.";

fn build(name: &str, chosen: Method) -> Item {
    let mut item = build_folder("app", name, "folder", Size::Exact(1_000_000), 30);
    if let Target::Path { method, .. } = &mut item.target {
        *method = chosen;
    }
    item
}

fn review(items: Vec<Item>) -> (Person, String) {
    let mut person = Person::see(Tool::Purge, items);
    person.resize(140, 40);
    person.press(KeyCode::Enter);
    let page = person.look();
    (person, page)
}

#[test]
fn a_review_says_that_everything_goes_to_the_trash() {
    let (mut person, page) = review(vec![build("old", Method::Trash)]);
    assert!(page.contains("Will be moved to the Trash"), "{page}");
    assert!(page.contains(WHEN_IT_IS_FREE), "{page}");
    assert!(!page.contains("permanently"), "{page}");
    person.press(KeyCode::Enter);
    let page = person.look();
    assert!(page.contains("Move 1 item (1 MB) to the Trash?"), "{page}");
}

#[test]
fn a_review_of_both_says_it_at_each_item_of_the_trash() {
    let items = vec![build("old", Method::Trash), build("target", Method::Delete)];
    let (_, page) = review(items);
    let title = "Will be removed permanently, except what goes to the Trash";
    assert!(page.contains(title), "{page}");
    assert_eq!(page.matches("Goes to the Trash").count(), 1, "{page}");
    let (old, mark) = (
        page.find(" old ").unwrap(),
        page.find("Goes to the Trash").unwrap(),
    );
    let after = page.find(" target ").unwrap();
    assert!(old < mark && (mark < after || after < old), "{page}");
}

#[test]
fn clean_is_scanned_again_after_something_went_to_the_trash() {
    for (method, expected) in [(Method::Trash, 2), (Method::Delete, 1)] {
        let mut person = Person::see(Tool::Clean, Vec::new());
        person.type_key('4');
        person.finish_scan(Tool::Purge, vec![build("old", method)]);
        person.press(KeyCode::Enter);
        person.press(KeyCode::Enter);
        person.press(KeyCode::Enter);
        person.app.update(Message::Applied(Ok(Report::default())));
        let effects = person.press(KeyCode::Enter);
        assert_eq!(effects.len(), expected, "{method:?}");
        let is_clean = |effect: &Effect| matches!(effect, Effect::StartScan(Tool::Clean));
        assert_eq!(effects.iter().any(is_clean), method == Method::Trash);
    }
}

#[test]
fn a_review_without_the_trash_reads_as_before() {
    let (_, page) = review(vec![build("target", Method::Delete)]);
    assert!(page.contains("Will be removed permanently"), "{page}");
    assert!(!page.contains("Trash"), "{page}");
}

#[test]
fn the_result_names_the_trash_that_was_used() {
    let (mut person, _) = review(vec![build("old", Method::Trash)]);
    person.press(KeyCode::Enter);
    person.press(KeyCode::Enter);
    let report = Report {
        trashed: 1,
        in_trash: Size::Exact(1_000_000),
        in_trash_at: Some("/home/zoe/.local/share/Trash".into()),
        ..Report::default()
    };
    person.app.update(Message::Applied(Ok(report)));
    let page = person.look();
    assert!(
        page.contains("Moved to the Trash at ~/.local/share/Trash: 1 item"),
        "{page}"
    );
}

#[test]
fn the_keys_under_the_question_say_what_they_do() {
    let keep = |chosen: &[Method]| {
        let names = ["old", "older"].into_iter().zip(chosen);
        names.map(|(name, chosen)| build(name, *chosen)).collect()
    };
    for (chosen, expected) in [
        (
            &[Method::Trash][..],
            "Press Enter or y to move to the Trash, Esc to go back.",
        ),
        (
            &[Method::Delete],
            "Press Enter or y to remove, Esc to go back.",
        ),
        (
            &[Method::Trash, Method::Delete],
            "Press Enter or y to go on, Esc to go back.",
        ),
    ] {
        let (mut person, _) = review(keep(chosen));
        person.press(KeyCode::Enter);
        let page = person.look();
        assert!(page.contains(expected), "{page}");
    }
}

#[test]
fn what_may_be_unique_goes_to_the_trash_with_y_only() {
    let item = build("old", Method::Trash);
    let item = leave_unticked(item, Risk::Data, "it may be unique");
    let mut person = Person::see(Tool::Purge, vec![item]);
    person.resize(140, 40);
    person.type_key(' ');
    person.press(KeyCode::Enter);
    person.press(KeyCode::Enter);
    let page = person.look();
    assert!(page.contains("Press y to move to the Trash, Esc"), "{page}");
    person.press(KeyCode::Enter);
    let notice = person.read_notice();
    assert!(notice.contains("Press y to move to the Trash"), "{notice}");
}
