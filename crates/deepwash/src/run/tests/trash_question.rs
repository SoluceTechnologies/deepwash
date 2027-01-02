use std::path::PathBuf;

use deepwash_core::model::{Item, Method, Plan, Selection, Target};

use super::fixtures::describe_item;
use crate::out::text::Painter;
use crate::run::{Findings, describe_question};

const WHEN_IT_IS_FREE: &str =
    "What goes to the Trash frees its space only when the Trash is emptied.";

fn throw_away(place: &str) -> Item {
    let mut item = describe_item(place);
    if let Target::Path { path, method, .. } = &mut item.target {
        *path = PathBuf::from(place);
        *method = Method::Trash;
    }
    item
}

fn choose(items: Vec<Item>) -> Findings {
    let plan = Plan {
        items,
        ..Plan::default()
    };
    Findings {
        selection: Selection::preselected(&plan),
        plan,
        ..Findings::default()
    }
}

fn ask(items: Vec<Item>) -> String {
    describe_question(&choose(items), None, Painter::plain())
}

#[test]
fn what_goes_to_the_trash_is_never_asked_as_a_permanent_removal() {
    let question = ask(vec![throw_away("/downloads/a"), throw_away("/downloads/b")]);
    let expected = format!("{WHEN_IT_IS_FREE}\nMove 2 items (20 B) to the Trash?");
    assert_eq!(question, expected);
}

#[test]
fn what_will_not_be_written_down_is_named_as_it_goes() {
    for (item, expected) in [
        (
            throw_away("/downloads/a"),
            "What goes to the Trash will not",
        ),
        (describe_item("/caches/a"), "What is removed will not"),
    ] {
        let findings = choose(vec![item]);
        let question = describe_question(&findings, Some("the disk is full"), Painter::plain());
        let expected = format!("{expected} be written down: the disk is full.\n");
        assert!(question.starts_with(&expected), "{question}");
    }
}

#[test]
fn a_choice_with_both_says_both() {
    let question = ask(vec![describe_item("/caches/a"), throw_away("/downloads/b")]);
    let expected = format!(
        "{WHEN_IT_IS_FREE}\nPermanently remove 1 item (10 B) and move 1 item (10 B) to the Trash?"
    );
    assert_eq!(question, expected);
}

#[test]
fn what_is_inside_an_item_of_the_trash_goes_there_with_it() {
    let question = ask(vec![
        throw_away("/downloads/a"),
        describe_item("/downloads/a/cache"),
    ]);
    let expected = format!("{WHEN_IT_IS_FREE}\nMove 2 items (10 B) to the Trash?");
    assert_eq!(question, expected);
    let question = ask(vec![describe_item("/caches/a")]);
    assert_eq!(question, "Permanently remove 1 item (10 B)?");
}
