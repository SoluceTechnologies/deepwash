use std::time::{Duration, Instant};

use super::fixtures::*;
use crate::model::{Plan, Selection, SelectionError};

const OUTER_ID: &str = "app>target";
const INNER_ID: &str = "app>target>gen>node_modules";
const SIBLING_ID: &str = "app>target-old";

fn nest() -> Plan {
    build_plan([
        build_folder(&["app", "target"], 100),
        build_folder(&["app", "target", "gen", "node_modules"], 40),
        build_folder(&["app", "target-old"], 7),
    ])
}

fn exclude(plan: &Plan, id: &str) -> Selection {
    let mut selection = Selection::preselected(plan);
    selection.apply_flags(plan, &[], &to_ids(&[id])).unwrap();
    selection
}

#[test]
fn an_exclusion_covers_everything_inside_the_folder() {
    let plan = nest();
    let mut selection = exclude(&plan, OUTER_ID);
    assert_eq!(list_ticked_ids(&selection), [SIBLING_ID]);
    let reasons = selection.explain_what_stays(&plan);
    assert_eq!(reasons.len(), 1);
    assert_eq!(
        reasons[INNER_ID],
        "it is inside 'app>target', which is excluded"
    );
    selection
        .apply_flags(&plan, &to_ids(&[INNER_ID]), &[])
        .unwrap();
    assert_eq!(list_ticked_ids(&selection), [SIBLING_ID]);
}

#[test]
fn an_exclusion_wins_over_every_later_tick() {
    let plan = nest();
    let mut selection = exclude(&plan, OUTER_ID);
    selection.select_all(&plan);
    assert_eq!(list_ticked_ids(&selection), [SIBLING_ID]);
    assert_eq!(
        selection.toggle(&plan, OUTER_ID).unwrap_err().to_string(),
        "target cannot be selected: it is excluded"
    );
    assert_eq!(
        selection.toggle(&plan, INNER_ID).unwrap_err().to_string(),
        "node_modules cannot be selected: it is inside 'app>target', which is excluded"
    );
    selection.clear();
    selection.select_all(&plan);
    assert_eq!(list_ticked_ids(&selection), [SIBLING_ID]);
}

#[test]
fn a_folder_hidden_by_a_filter_can_be_excluded_with_what_it_holds() {
    let mut plan = nest();
    plan.hide_items(|item| item.id == OUTER_ID);
    let selection = exclude(&plan, OUTER_ID);
    assert_eq!(list_ticked_ids(&selection), [SIBLING_ID]);
}

#[test]
fn a_refused_request_excludes_nothing() {
    let plan = nest();
    let mut selection = Selection::preselected(&plan);
    let before = selection.clone();
    let error = selection.apply_flags(&plan, &to_ids(&["missing"]), &to_ids(&[OUTER_ID]));
    let id = "missing".into();
    assert_eq!(error, Err(SelectionError::UnknownId { id }));
    assert_eq!(selection, before);
}

#[test]
fn thousands_of_exclusions_are_compared_quickly() {
    let names: Vec<String> = (0..10_000).map(|index| format!("app-{index}")).collect();
    let items = names.iter().flat_map(|name| {
        let outer = build_folder(&[name, "target"], 2);
        [outer, build_folder(&[name, "target", "inner"], 1)]
    });
    let plan = build_plan(items);
    let outer_ids: Vec<String> = names.iter().map(|name| format!("{name}>target")).collect();
    let mut selection = Selection::preselected(&plan);
    let started = Instant::now();
    selection.apply_flags(&plan, &[], &outer_ids).unwrap();
    assert!(list_ticked_ids(&selection).is_empty());
    assert_eq!(selection.explain_what_stays(&plan).len(), 10_000);
    assert!(started.elapsed() < Duration::from_secs(10));
}

#[test]
fn a_folder_that_holds_an_excluded_one_stays_when_a_new_scan_no_longer_lists_it() {
    let mut plan = nest();
    let mut selection = exclude(&plan, INNER_ID);
    plan.items.retain(|item| item.id != INNER_ID);
    selection.select_all(&plan);
    assert_eq!(list_ticked_ids(&selection), [SIBLING_ID]);
    let reason = format!("removing it would also remove '{INNER_ID}', which is excluded");
    let refusal = selection.toggle(&plan, OUTER_ID).unwrap_err();
    assert_eq!(
        refusal.to_string(),
        format!("target cannot be selected: {reason}")
    );
    let refused = selection.tick_what_may_go(&plan, &to_ids(&[OUTER_ID]));
    assert_eq!(refused, [(OUTER_ID.to_string(), refusal)]);
    let reasons = selection.explain_what_stays(&plan);
    assert_eq!(reasons.len(), 1);
    assert_eq!(reasons[OUTER_ID], reason);
}
