use std::path::PathBuf;
use std::sync::mpsc::{Receiver, Sender};

use deepwash_core::exec::ApplyEvent;
use deepwash_core::journal::Outcome;
use deepwash_core::model::{
    CancelToken, Filters, Item, Method, OwnerCommand, Plan, Provider, ProviderError, ScanEvent,
    Selection, Size, State, Target, Tool,
};

use super::fixtures::describe_item;
use crate::cli::ItemChoice;
use crate::out::text::{Painter, describe_plan, describe_report};
use crate::out::way_out::WayOut;
use crate::run::applications::{list_what_is_still_there, put_applications_in_order};
use crate::run::choice::choose;
use crate::run::question::describe_question;
use crate::run::{Done, Findings, ItemResult, Observer, Results};

struct Nothing;

impl Provider for Nothing {
    fn tool(&self) -> Tool {
        Tool::Uninstall
    }

    fn scan(&self, _: &CancelToken, _: &Sender<ScanEvent>) -> Result<(), ProviderError> {
        Ok(())
    }
}

struct Deaf;

impl Observer for Deaf {
    fn note_detail(&mut self, _: &str) {}
    fn note_waiting(&mut self, _: &str) {}
    fn note_found(&mut self, _: &ScanEvent) {}
    fn follow_removal(&mut self, _: &Plan, _: &CancelToken, _: &Receiver<ApplyEvent>) -> Results {
        Results::new()
    }
}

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
fn what_cannot_go_in_the_middle_of_the_list_moves_nothing_else_with_it() {
    let refused = Item {
        state: State::Protected("made-up".into()),
        ..describe_application("refused", 5)
    };
    let plan = Plan {
        items: vec![
            describe_application("first", 9),
            refused,
            leave_behind("data of last", &["last"]),
            describe_application("last", 1),
        ],
        ..Plan::default()
    };
    let text = describe_plan(&find(plan), Painter::plain());
    let (going, staying) = text.split_once("Cannot be uninstalled from here").unwrap();
    for name in ["first", "last", "data of last"] {
        assert!(going.contains(name) && !staying.contains(name), "{text}");
    }
    assert!(staying.contains("refused"), "{text}");
}

#[test]
fn a_leftover_whose_application_a_filter_hides_is_still_listed() {
    let plan = Plan {
        items: vec![leave_behind("data of hidden", &["hidden"])],
        ..Plan::default()
    };
    let text = describe_plan(&find(plan), Painter::plain());
    assert!(text.contains("data of hidden"), "{text}");
}

#[test]
fn two_applications_of_one_name_are_told_apart() {
    let describe = |package: &str| Item {
        label: "Draw".into(),
        group: "flatpak".into(),
        details: vec![("Package".into(), package.into())],
        ..describe_application(package, 1)
    };
    let plan = Plan {
        items: vec![
            describe("org.acme.Draw/x86_64/stable"),
            describe("org.acme.Draw/x86_64/beta"),
            describe_application("Notes", 1),
        ],
        ..Plan::default()
    };
    let text = describe_plan(
        &Findings {
            plan,
            ..Findings::default()
        },
        Painter::plain(),
    );
    for shown in [
        "Draw (Flatpak, org.acme.Draw/x86_64/beta)",
        "x86_64/stable)",
    ] {
        assert!(text.contains(shown), "{text}");
    }
}

fn find(plan: Plan) -> Findings {
    Findings {
        selection: Selection::preselected(&plan),
        plan,
        ..Findings::default()
    }
}

#[test]
fn a_leftover_takes_what_is_inside_it_and_one_that_was_refused_says_why_it_is_still_there() {
    let mut cache = leave_behind("data/cache", &["a"]);
    let mut data = leave_behind("data", &["a"]);
    let mut application = describe_application("a", 1);
    for item in [&mut cache, &mut data, &mut application] {
        item.preselected = false;
    }
    let plan = Plan {
        items: vec![application, cache, data],
        ..Plan::default()
    };
    let choose_data = |mut findings: Findings| {
        let choice = ItemChoice {
            select: vec!["a".into(), "data".into()],
            ..ItemChoice::default()
        };
        choose(&mut findings, &choice, Filters::default(), false).unwrap();
        findings
    };
    let findings = choose_data(find(plan.clone()));
    assert_eq!(findings.count_ticked(), 3, "{:?}", findings.refused_choices);
    let mut plan = plan;
    plan.items[1].state = State::Protected("made-up reason".into());
    let findings = choose_data(find(plan));
    assert_eq!(findings.count_ticked(), 1);
    let gone = ItemResult {
        outcome: Outcome::Removed,
        freed: Size::Exact(1),
    };
    let mut done = Done {
        results: [("a".to_string(), gone)].into(),
        ..Done::default()
    };
    let cancel = CancelToken::new();
    list_what_is_still_there(&Nothing, &findings, &mut done, (&mut Deaf, &cancel));
    let painter = Painter::plain();
    let text = describe_report(&done.report, WayOut::ForGood, painter);
    assert!(
        text.contains("/home/zoe/data/cache, because made-up reason"),
        "{text}"
    );
    assert!(
        text.contains("Still there: /home/zoe/data, because"),
        "{text}"
    );
    assert!(!text.contains("not selected:"), "{text}");
}

#[test]
fn the_question_counts_applications_and_what_they_leave_behind() {
    let ask = |items: Vec<Item>| {
        let findings = find(Plan {
            items,
            ..Plan::default()
        });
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
