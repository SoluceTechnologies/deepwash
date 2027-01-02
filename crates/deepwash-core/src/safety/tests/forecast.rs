use std::path::{Path, PathBuf};

use super::fixtures::{GateOptions, TemporaryHome, describe_engine_object, with_method};
use crate::exec::Trash;
use crate::model::{DockerKind, Item, Method, Plan, Selection, Size, State};
use crate::platform::metadata;
use crate::providers::analyze::{Marked, plan_removal};
use crate::safety::Refusal;
use crate::safety::forecast::mark_items_refused_by;

fn forecast(home: &TemporaryHome, options: GateOptions, items: Vec<Item>) -> Plan {
    forecast_with(&Trash::made_up_in(&home.dirs.home), home, options, items)
}

fn forecast_with(
    trash: &Trash,
    home: &TemporaryHome,
    options: GateOptions,
    items: Vec<Item>,
) -> Plan {
    let gate = home.build_unguarded_gate(options).ok().unwrap();
    let mut plan = Plan {
        items,
        ..Plan::default()
    };
    mark_items_refused_by(gate, trash, &mut plan);
    plan
}

fn read_refusal(item: &Item) -> &str {
    match &item.state {
        State::Protected(reason) => reason,
        other => panic!("a refusal was expected, not {other:?}"),
    }
}

fn read_skip(item: &Item) -> &str {
    match &item.state {
        State::Skipped(reason) => reason,
        other => panic!("a skipped item was expected, not {other:?}"),
    }
}

#[test]
fn a_kept_or_protected_item_says_so_before_the_removal_and_cannot_be_ticked() {
    let home = TemporaryHome::new();
    let kept = home.create_folder("projects/kept/target");
    let protected = home.create_folder(".ssh");
    let free = home.create_folder("projects/app/target");
    let options = GateOptions {
        keep: vec![home.path("projects/kept")],
        ..GateOptions::default()
    };
    let items = [("kept", kept), ("protected", protected), ("free", free)].map(|(id, path)| Item {
        id: id.into(),
        ..home.describe(&path)
    });

    let mut plan = forecast(&home, options, items.to_vec());

    assert!(read_refusal(&plan.items[0]).contains("your keep list"));
    assert!(read_refusal(&plan.items[1]).contains("never removes"));
    assert_eq!(plan.items[2], items[2]);
    let mut selection = Selection::preselected(&plan);
    assert!(selection.holds(&plan.items[2]));
    assert!(!selection.holds(&plan.items[0]));
    assert!(selection.toggle(&plan, "kept").is_err());
    plan.items[0].state = State::Available;
    assert!(selection.toggle(&plan, "kept").is_ok());
}

#[test]
fn an_item_outside_the_sandbox_says_so_before_the_removal() {
    let home = TemporaryHome::new();
    let sandbox = home.create_folder("sandbox");
    let outside = home.create_folder("projects/app/target");
    let options = GateOptions {
        sandbox: Some(sandbox.as_os_str()),
        ..GateOptions::default()
    };
    let plan = forecast(&home, options, vec![home.describe(&outside)]);
    assert!(read_refusal(&plan.items[0]).contains("DEEPWASH_SANDBOX"));
}

#[test]
fn a_reason_found_by_the_scan_and_an_engine_object_are_left_as_they_are() {
    let home = TemporaryHome::new();
    let skipped = Item {
        state: State::Skipped("it holds files tracked by Git".into()),
        ..home.describe(&home.create_folder("projects/app/target"))
    };
    let items = vec![skipped, describe_engine_object(DockerKind::Volume)];
    let plan = forecast(&home, GateOptions::default(), items.clone());
    assert_eq!(plan.items, items);
}

fn mark_by_hand(root: &Path, paths: &[PathBuf]) -> Vec<Item> {
    let mark = |path: &PathBuf| Marked {
        path: path.clone(),
        shown: metadata(path).unwrap(),
        size: Size::Exact(1),
        files: 0,
        newest: None,
        holds_shared_files: false,
        imprint: 0,
    };
    let marks: Vec<Marked> = paths.iter().map(mark).collect();
    plan_removal(root, &marks).items
}

#[test]
fn a_protected_folder_that_was_marked_by_hand_is_not_available_with_the_reason() {
    let home = TemporaryHome::new();
    let protected = home.create_folder(".ssh");
    let first_folder = home.create_folder("Documents");
    let free = home.create_folder("Documents/old");
    let marked = mark_by_hand(&home.dirs.home, &[protected, first_folder, free]);

    let plan = forecast(&home, GateOptions::default(), marked);

    assert!(read_refusal(&plan.items[0]).contains("never removes"));
    assert!(read_refusal(&plan.items[1]).contains("never removes"));
    if cfg!(target_os = "linux") {
        assert_eq!(plan.items[2].state, State::Available);
    } else {
        let reason = read_skip(&plan.items[2]);
        assert!(reason.contains("this test has no Trash"), "{reason}");
    }
}

#[test]
fn what_was_marked_by_hand_is_refused_when_its_guard_is_missing() {
    let home = TemporaryHome::new();
    let free = home.create_folder("Documents/old");
    let marked = mark_by_hand(&home.dirs.home, &[free]);
    let refusal = home.open_gate().check(&marked[0]).err().unwrap();
    assert!(matches!(refusal, Refusal::NoGuard { .. }), "{refusal}");
}

#[test]
fn what_the_trash_cannot_take_is_not_available_and_says_why() {
    let home = TemporaryHome::new();
    let file = home.create_file("Downloads/setup.pkg");
    let item = |method| vec![with_method(home.describe(&file), method)];
    let trash = Trash::closed();
    let plan = forecast_with(&trash, &home, GateOptions::default(), item(Method::Trash));
    let reason = read_skip(&plan.items[0]);
    assert!(reason.contains("cannot go to the Trash"), "{reason}");
    assert!(!Selection::preselected(&plan).holds(&plan.items[0]));
    let plan = forecast_with(&trash, &home, GateOptions::default(), item(Method::Delete));
    assert_eq!(plan.items[0].state, State::Available);
    if cfg!(target_os = "linux") {
        let plan = forecast(&home, GateOptions::default(), item(Method::Trash));
        assert_eq!(plan.items[0].state, State::Available);
        assert!(!home.path(".local").exists());
    }
}
