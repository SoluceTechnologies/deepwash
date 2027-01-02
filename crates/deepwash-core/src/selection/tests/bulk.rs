use std::time::{Duration, Instant};

use super::fixtures::*;
use crate::model::{Item, Risk, Selection, State};

#[test]
fn preselected_skips_data_unavailable_and_blocked_items() {
    let plan = build_plan([
        Item {
            blocked_by: to_ids(&["container"]),
            ..build_preselected_item("image")
        },
        build_preselected_item("container"),
        Item {
            risk: Risk::Data,
            ..build_preselected_item("volume")
        },
        Item {
            state: State::Skipped("in use".into()),
            ..build_preselected_item("running-container")
        },
        Item {
            blocked_by: to_ids(&["volume"]),
            ..build_preselected_item("image-behind-volume")
        },
        build_item("stopped-container"),
    ]);
    assert_eq!(
        list_ticked_ids(&Selection::preselected(&plan)),
        ["container", "image"]
    );
    assert_eq!(
        Selection::preselected(&build_never_tickable_plan()),
        Selection::default()
    );
}

#[test]
fn data_is_never_ticked_in_bulk() {
    let plan = build_plan([
        build_item("build-cache"),
        Item {
            risk: Risk::Data,
            ..build_item("volume")
        },
        build_blocked_item("image-behind-volume", "volume"),
        Item {
            state: State::Protected("system".into()),
            ..build_item("system-network")
        },
    ]);
    let mut selection = Selection::default();
    selection.select_all(&plan);
    assert_eq!(list_ticked_ids(&selection), ["build-cache"]);
    assert!(!selection.has_data(&plan));

    selection.toggle(&plan, "volume").unwrap();
    selection.select_all(&plan);
    assert_eq!(
        list_ticked_ids(&selection),
        ["build-cache", "image-behind-volume", "volume"],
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
    assert_eq!(
        list_ticked_ids(&selection),
        ["base-image", "container", "image"]
    );

    let mut selection = Selection::default();
    selection.select_all(&build_never_tickable_plan());
    assert_eq!(selection, Selection::default());
}

#[test]
fn items_sharing_an_id_are_never_ticked_in_bulk() {
    let plan = build_plan([
        build_preselected_item("duplicated-image"),
        build_preselected_item("duplicated-image"),
        build_blocked_item("base-of-duplicated-image", "duplicated-image"),
        build_preselected_item("container"),
    ]);
    assert_eq!(
        list_ticked_ids(&Selection::preselected(&plan)),
        ["container"]
    );

    let mut selection = Selection::default();
    selection.select_all(&plan);
    assert_eq!(list_ticked_ids(&selection), ["container"]);
}

#[test]
fn thousands_of_blocked_or_holding_items_are_explained_quickly() {
    let names: Vec<String> = (0..3_000).map(|index| format!("app-{index}")).collect();
    let items = names.iter().flat_map(|name| {
        let mut inner = build_folder(&[name, "target", "inner"], 1);
        inner.risk = Risk::Data;
        let blocked = build_blocked_item(&format!("blocked-{name}"), "gone");
        [build_folder(&[name, "target"], 2), inner, blocked]
    });
    let plan = build_plan(items);
    let holders = names.iter().map(|name| format!("{name}>target"));
    let blocked = names.iter().map(|name| format!("blocked-{name}"));
    let named: Vec<String> = holders.chain(blocked).collect();
    let started = Instant::now();
    let refused = Selection::default().tick_what_may_go(&plan, &named);
    assert!(started.elapsed() < Duration::from_secs(10));
    assert_eq!(refused.len(), 6_000);
    let find_reason = |id: &str| {
        let mut found = refused.iter().filter(|(refused, _)| refused == id);
        found.next().unwrap().1.to_string()
    };
    assert!(find_reason("app-7>target").contains("'app-7>target>inner'"));
    assert!(find_reason("blocked-app-7").contains("before gone"));
}
