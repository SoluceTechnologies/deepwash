#[cfg(target_os = "linux")]
use super::fixtures::report_not_run;
use super::fixtures::{GateOptions, TemporaryHome, describe_engine_object, with_method};
use crate::exec::Trash;
use crate::model::{DockerKind, Item, Method, Plan, Selection, State, Tool};
use crate::providers::NO_RULE_KNOWS_THEM;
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
        State::Protected(reason) => &reason.text,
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
    let in_short = [0, 1].map(|index| match &plan.items[index].state {
        State::Protected(reason) => reason.in_short,
        other => panic!("{other:?}"),
    });
    assert_eq!(in_short, ["kept", "protected"]);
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

#[test]
fn a_large_folder_that_no_rule_knows_is_left_out_when_it_is_kept_or_protected() {
    let home = TemporaryHome::new();
    let names = [
        ".cache/kept",
        ".cache/holds-kept",
        ".cache/.ssh",
        ".cache/other",
    ];
    let items = names.map(|name| Item {
        id: name.into(),
        tool: Tool::Clean,
        group: NO_RULE_KNOWS_THEM.into(),
        state: State::Skipped("no cleanup rule knows this folder".into()),
        ..home.describe(&home.create_folder(name))
    });
    let options = GateOptions {
        keep: vec![
            home.path(".cache/kept"),
            home.create_folder(".cache/holds-kept/deep"),
        ],
        ..GateOptions::default()
    };
    let plan = forecast(&home, options, items.to_vec());
    assert_eq!(plan.items, [items[3].clone()]);
}

#[test]
fn what_the_trash_cannot_take_is_not_available_and_says_why() {
    let home = TemporaryHome::new();
    let file = home.create_file("Downloads/setup.pkg");
    let item = |method| vec![with_method(home.describe(&file), method)];
    let trash = Trash::closed();
    let plan = forecast_with(&trash, &home, GateOptions::default(), item(Method::Trash));
    let State::Skipped(reason) = &plan.items[0].state else {
        panic!("{:?}", plan.items[0].state);
    };
    let reason = &reason.text;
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

#[cfg(target_os = "linux")]
#[test]
fn a_trash_on_another_disk_refuses_and_names_permanent() {
    let home = TemporaryHome::new();
    let file = home.create_file("Downloads/setup.deb");
    let item = with_method(home.describe(&file), Method::Trash);
    let Ok(memory) = tempfile::TempDir::new_in("/dev/shm") else {
        return report_not_run("no folder can be made in /dev/shm");
    };
    let trash = Trash::at(&memory.path().join("Trash"));
    for (tool, is_named) in [(Tool::Installer, true), (Tool::Clean, false)] {
        let item = Item {
            tool,
            ..item.clone()
        };
        let plan = forecast_with(&trash, &home, GateOptions::default(), vec![item]);
        let State::Skipped(reason) = &plan.items[0].state else {
            panic!("{:?}", plan.items[0].state);
        };
        let reason = &reason.text;
        assert!(reason.contains("another disk or filesystem"), "{reason}");
        let names_it = reason.contains("'deepwash installer --permanent'");
        assert_eq!(names_it, is_named, "{reason}");
    }
}
