use super::fixtures::*;
use crate::model::{Item, Risk, Selection, Size, State};

#[test]
fn preselected_skips_data_unavailable_and_blocked_items() {
    let plan = build_plan([
        Item {
            blocked_by: to_ids(&["a"]),
            ..build_preselected_item("b")
        },
        build_preselected_item("a"),
        Item {
            risk: Risk::Data,
            ..build_preselected_item("data")
        },
        Item {
            state: State::Skipped("in use".into()),
            ..build_preselected_item("busy")
        },
        Item {
            blocked_by: to_ids(&["data"]),
            ..build_preselected_item("behind-data")
        },
        build_item("plain"),
    ]);
    assert_eq!(list_ticked_ids(&Selection::preselected(&plan)), ["a", "b"]);
    assert_eq!(
        Selection::preselected(&build_never_tickable_plan()),
        Selection::default()
    );
}

#[test]
fn data_is_never_ticked_in_bulk() {
    let plan = build_plan([
        build_item("a"),
        Item {
            risk: Risk::Data,
            ..build_item("data")
        },
        build_blocked_item("behind-data", "data"),
        Item {
            state: State::Protected("system".into()),
            ..build_item("kept")
        },
    ]);
    let mut selection = Selection::default();
    selection.select_all(&plan);
    assert_eq!(list_ticked_ids(&selection), ["a"]);
    assert!(!selection.has_data(&plan));

    selection.toggle(&plan, "data").unwrap();
    selection.select_all(&plan);
    assert_eq!(
        list_ticked_ids(&selection),
        ["a", "behind-data", "data"],
        "data ticked by hand stays and unblocks the rest"
    );
    assert!(selection.has_data(&plan));

    selection.clear();
    assert_eq!(selection, Selection::default());
}

#[test]
fn select_all_handles_chains_and_cycles() {
    let mut selection = Selection::default();
    selection.select_all(&build_chain_listed_backwards());
    assert_eq!(list_ticked_ids(&selection), ["a", "b", "c"]);

    let mut selection = Selection::default();
    selection.select_all(&build_never_tickable_plan());
    assert_eq!(selection, Selection::default());
}

#[test]
fn total_sums_ticked_items() {
    let plan = build_plan([
        Item {
            size: Size::Unknown,
            ..build_item("u")
        },
        Item {
            size: Size::Unknown,
            ..build_item("v")
        },
        Item {
            size: Size::Exact(5),
            ..build_item("e")
        },
    ]);
    let mut selection = Selection::default();
    assert_eq!(selection.total(&plan), Size::Exact(0));
    selection.toggle(&plan, "u").unwrap();
    selection.toggle(&plan, "v").unwrap();
    assert_eq!(selection.total(&plan), Size::Unknown);
    selection.toggle(&plan, "e").unwrap();
    assert_eq!(selection.total(&plan), Size::AtLeast(5));
}

#[test]
fn items_sharing_an_id_are_never_ticked_in_bulk() {
    let plan = build_plan([
        build_preselected_item("twin"),
        build_preselected_item("twin"),
        build_blocked_item("behind-twin", "twin"),
        build_preselected_item("a"),
    ]);
    assert_eq!(list_ticked_ids(&Selection::preselected(&plan)), ["a"]);

    let mut selection = Selection::default();
    selection.select_all(&plan);
    assert_eq!(list_ticked_ids(&selection), ["a"]);
}
