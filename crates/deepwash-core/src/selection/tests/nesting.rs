use std::time::{Duration, Instant};

use super::fixtures::*;
use crate::model::{Item, Plan, Risk, Selection, SelectionError, Size, State};

const OUTER: [&str; 2] = ["app", "target"];
const INNER: [&str; 4] = ["app", "target", "gen", "node_modules"];
const OUTER_ID: &str = "app>target";
const INNER_ID: &str = "app>target>gen>node_modules";

fn nest(change: impl FnOnce(&mut Item)) -> Plan {
    let mut inner = build_folder(&INNER, 40);
    change(&mut inner);
    build_plan([build_folder(&OUTER, 100), inner])
}

fn assert_outer_is_refused(plan: &Plan) {
    let mut selection = Selection::preselected(plan);
    assert!(!selection.holds(&plan.items[0]));
    selection.select_all(plan);
    assert!(!selection.holds(&plan.items[0]));
    let refusal = selection.toggle(plan, OUTER_ID).unwrap_err();
    let message = refusal.to_string();
    assert!(message.contains(INNER_ID), "{message}");
    let named = selection.apply_flags(plan, &to_ids(&[OUTER_ID]), &[]);
    assert_eq!(named.unwrap_err(), refusal);
}

#[test]
fn an_item_that_holds_an_unticked_one_is_never_ticked() {
    assert_outer_is_refused(&nest(|inner| inner.risk = Risk::Data));
    assert_outer_is_refused(&nest(|inner| inner.state = State::Skipped("open".into())));
    assert_outer_is_refused(&nest(|inner| inner.state = State::Protected("kept".into())));
    let not_by_default = nest(|inner| inner.preselected = false);
    assert_eq!(
        Selection::preselected(&not_by_default),
        Selection::default()
    );
}

#[test]
fn an_item_that_holds_a_hidden_one_is_never_ticked() {
    let mut plan = nest(|_| {});
    plan.hide_items(|item| item.id == INNER_ID);
    assert_eq!(plan.items.len(), 1);
    assert_outer_is_refused(&plan);
}

#[test]
fn excluding_or_unticking_the_inner_item_unticks_the_outer_one() {
    let plan = nest(|_| {});
    let both = Selection::preselected(&plan);
    assert_eq!(list_ticked_ids(&both), [OUTER_ID, INNER_ID]);
    let mut excluded = both.clone();
    excluded
        .apply_flags(&plan, &[], &to_ids(&[INNER_ID]))
        .unwrap();
    assert!(list_ticked_ids(&excluded).is_empty());
    let mut unticked = both;
    unticked.toggle(&plan, INNER_ID).unwrap();
    assert!(list_ticked_ids(&unticked).is_empty());
}

#[test]
fn naming_both_items_ticks_both() {
    let plan = nest(|inner| inner.risk = Risk::Data);
    let mut selection = Selection::default();
    let both = to_ids(&[OUTER_ID, INNER_ID]);
    selection.apply_flags(&plan, &both, &[]).unwrap();
    assert_eq!(list_ticked_ids(&selection), [OUTER_ID, INNER_ID]);
}

#[test]
fn a_refusal_deep_inside_reaches_every_item_above() {
    let mut plan = nest(|_| {});
    let mut deepest = build_folder(&["app", "target", "gen", "node_modules", "data"], 1);
    deepest.risk = Risk::Data;
    plan.items.push(deepest);
    plan.items.push(build_folder(&["app", "target-old"], 7));
    let selection = Selection::preselected(&plan);
    assert_eq!(list_ticked_ids(&selection), ["app>target-old"]);
    let reasons = selection.explain_what_stays_inside(&plan);
    assert_eq!(reasons.len(), 2);
    assert!(reasons[OUTER_ID].contains("which is not ticked"));
}

#[test]
fn an_item_that_waits_for_a_blocker_keeps_what_holds_it() {
    let plan = nest(|inner| inner.blocked_by = vec!["gone".into()]);
    assert_eq!(Selection::preselected(&plan), Selection::default());
}

#[test]
fn a_folder_listed_twice_needs_both_ticks() {
    let mut twin = build_folder(&OUTER, 100);
    twin.id = "twin".into();
    let plan = build_plan([build_folder(&OUTER, 100), twin]);
    let mut selection = Selection::preselected(&plan);
    assert_eq!(selection.total(&plan), Size::Exact(100));
    selection.toggle(&plan, "twin").unwrap();
    assert!(list_ticked_ids(&selection).is_empty());
}

#[test]
fn nested_ticked_items_count_once() {
    let mut plan = nest(|_| {});
    plan.items.push(build_folder(&["app", "target-old"], 7));
    let selection = Selection::preselected(&plan);
    assert_eq!(selection.total(&plan), Size::Exact(107));
}

#[test]
fn thousands_of_items_are_compared_quickly() {
    let names: Vec<String> = (0..20_000)
        .map(|index| format!("project-{index}"))
        .collect();
    let items = names.iter().flat_map(|name| {
        let outer = build_folder(&[name, "target"], 2);
        [outer, build_folder(&[name, "target", "inner"], 1)]
    });
    let plan = build_plan(items);
    let started = Instant::now();
    let selection = Selection::preselected(&plan);
    assert_eq!(selection.total(&plan), Size::Exact(40_000));
    assert!(started.elapsed() < Duration::from_secs(10));
}

#[test]
fn the_refusal_names_the_inner_item() {
    let error = SelectionError::HoldsUnticked {
        label: "target".into(),
        inner: "/app/target/inner".into(),
    };
    assert_eq!(
        error.to_string(),
        "target cannot be selected: removing it would also remove '/app/target/inner', which is not ticked"
    );
}
