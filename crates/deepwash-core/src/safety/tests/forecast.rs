use super::fixtures::{GateOptions, TemporaryHome, describe_engine_object};
use crate::model::{DockerKind, Item, Plan, Selection, State};
use crate::safety::forecast::mark_items_refused_by;

fn forecast(home: &TemporaryHome, options: GateOptions, items: Vec<Item>) -> Plan {
    let gate = home.build_unguarded_gate(options).ok().unwrap();
    let mut plan = Plan {
        items,
        ..Plan::default()
    };
    mark_items_refused_by(gate, &mut plan);
    plan
}

fn read_refusal(item: &Item) -> &str {
    match &item.state {
        State::Protected(reason) => reason,
        other => panic!("a refusal was expected, not {other:?}"),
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
