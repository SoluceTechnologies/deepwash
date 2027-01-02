use std::path::PathBuf;

use deepwash_core::model::{
    Item, Method, OwnerCommand, Plan, Selection, Size, State, Target, Tool,
};

use super::fixtures::describe_item;
use crate::out::text::Painter;
use crate::run::Findings;
use crate::run::applications::put_applications_in_order;
use crate::run::question::describe_question;

fn describe_application(name: &str, bytes: u64) -> Item {
    Item {
        tool: Tool::Uninstall,
        label: name.into(),
        size: Size::Exact(bytes),
        preselected: true,
        target: Target::Owner {
            command: OwnerCommand::AptRemove,
            command_line: vec!["apt-get".into(), name.into()],
            passed_on: Vec::new(),
            extra: vec![name.into()],
            place: None,
            also_changes: Vec::new(),
            shown: None,
        },
        ..describe_item(name)
    }
}

fn leave_behind(name: &str, owners: &[&str]) -> Item {
    let mut item = Item {
        tool: Tool::Uninstall,
        label: name.into(),
        preselected: true,
        blocked_by: owners.iter().map(|owner| (*owner).to_string()).collect(),
        ..describe_item(name)
    };
    if let Target::Path { path, method, .. } = &mut item.target {
        *path = PathBuf::from(format!("/home/zoe/{name}"));
        *method = Method::Trash;
    }
    item
}

#[test]
fn leftovers_stand_below_their_application_and_what_cannot_go_comes_last() {
    let locked = Item {
        state: State::Skipped("made-up".into()),
        ..describe_application("locked", 900)
    };
    let mut items = vec![
        leave_behind("data of small", &["small"]),
        locked,
        describe_application("small", 1),
        leave_behind("data of both", &["large", "small"]),
        describe_application("large", 50),
        leave_behind("cache of small", &["small"]),
        describe_application("Another", 1),
    ];
    put_applications_in_order(&mut items);
    let ids: Vec<&str> = items.iter().map(|item| item.id.as_str()).collect();
    let expected = [
        "large",
        "data of both",
        "Another",
        "small",
        "data of small",
        "cache of small",
        "locked",
    ];
    assert_eq!(ids, expected);
}

#[test]
fn the_question_counts_applications_and_what_they_leave_behind() {
    let ask = |items: Vec<Item>| {
        let plan = Plan {
            items,
            ..Plan::default()
        };
        let findings = Findings {
            selection: Selection::preselected(&plan),
            plan,
            ..Findings::default()
        };
        let question = describe_question(&findings, None, Painter::plain());
        (question.lines().last().unwrap().to_string(), question)
    };
    let (last, _) = ask(vec![
        describe_application("a", 1),
        describe_application("b", 2),
    ]);
    assert_eq!(last, "Uninstall 2 applications (3 B) for good?");
    let (last, whole) = ask(vec![
        describe_application("a", 1),
        leave_behind("data", &["a"]),
        leave_behind("cache", &["a"]),
    ]);
    let expected =
        "Uninstall 1 application (1 B) for good, and move 2 items left behind (20 B) to the Trash?";
    assert_eq!(last, expected);
    assert!(whole.contains("Uninstall: a\n"), "{whole}");
    assert!(whole.contains("Move to the Trash: data\n"), "{whole}");
    let bundle = Item {
        blocked_by: Vec::new(),
        ..leave_behind("bundle", &[])
    };
    let (last, _) = ask(vec![bundle, leave_behind("data", &["bundle"])]);
    let expected = "Move 1 application and 1 item left behind (20 B) to the Trash?";
    assert_eq!(last, expected);
}
