use std::path::PathBuf;

use deepwash_core::model::{Item, Method, Plan, Selection, State, Target};

use super::fixtures::describe_item;
use crate::out::text::{Painter, describe_plan};
use crate::run::Findings;
use crate::run::fates::advise_to_apply;
use crate::run::question::describe_question;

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

fn find(items: Vec<Item>) -> Findings {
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
    describe_question(&find(items), None, Painter::plain())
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
        let findings = find(vec![item]);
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

#[test]
fn the_list_says_what_goes_to_the_trash() {
    let list = |items| describe_plan(&find(items), Painter::plain());
    let text = list(vec![throw_away("/downloads/a")]);
    assert!(
        text.contains("/downloads/a (goes to the Trash)\n"),
        "{text}"
    );
    let mut stays = throw_away("/downloads/b");
    stays.state = State::Skipped("it is in use".into());
    let mut unticked = throw_away("/downloads/c");
    unticked.preselected = false;
    let text = list(vec![stays, unticked, describe_item("/caches/a")]);
    assert_eq!(text.matches("goes to the Trash").count(), 1, "{text}");
    let advice = "not selected: name it with --select to move it to the Trash\n";
    assert!(text.contains(advice), "{text}");
}

#[test]
fn the_last_line_of_a_list_names_the_trash_only_where_it_is_true() {
    let advise = |items| {
        let findings = find(items);
        advise_to_apply(&findings)
    };
    assert_eq!(
        advise(vec![throw_away("/downloads/a")]),
        "Nothing was moved. Use --apply to move what is selected to the Trash.\n"
    );
    assert_eq!(
        advise(vec![throw_away("/downloads/a"), describe_item("/caches/a")]),
        "Nothing was removed. Use --apply to remove what is selected, or move it to the Trash where the list says so.\n"
    );
    assert_eq!(
        advise(vec![describe_item("/caches/a")]),
        "Nothing was removed. Use --apply to remove.\n"
    );
}
