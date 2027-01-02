use std::path::PathBuf;

use super::fixtures::*;
use crate::model::{Item, OwnerCommand, Plan, Selection, SelectionError, Target, Ticks};

const STORE: [&str; 2] = ["tool", "store"];
const ALSO_CHANGED: [&str; 2] = ["cache", "tool"];

fn build_command() -> Item {
    Item {
        id: "owner:command".into(),
        label: "tool prune".into(),
        target: Target::Owner {
            command: OwnerCommand::PnpmStorePrune,
            command_line: vec!["tool".into(), "prune".into()],
            passed_on: Vec::new(),
            extra: Vec::new(),
            place: Some(STORE.iter().collect()),
            also_changes: vec![ALSO_CHANGED.iter().collect::<PathBuf>()],
            shown: None,
        },
        ..build_folder(&STORE, 100)
    }
}

fn holds_the_command(plan: &Plan, selection: &Selection) -> bool {
    selection.holds(&plan.items[0])
}

#[test]
fn a_command_cannot_be_ticked_when_what_it_changes_is_excluded() {
    for excluded in [
        &STORE[..],
        &["tool"],
        &["tool", "store", "deep"],
        &ALSO_CHANGED,
        &["cache"],
        &["cache", "tool", "deep"],
    ] {
        let plan = build_plan([build_command(), build_folder(excluded, 1)]);
        let mut selection = Selection::preselected(&plan);
        let id = excluded.join(">");
        selection.apply_flags(&plan, &[], &to_ids(&[&id])).unwrap();
        assert!(!holds_the_command(&plan, &selection), "{id}");
        let error = selection.toggle(&plan, "owner:command").unwrap_err();
        if excluded.first() == Some(&"cache") {
            let expected = format!("it also changes '{id}', which is excluded");
            assert_eq!(error.explain("tool prune"), expected);
        }
        let is_about_the_exclusion = matches!(
            error,
            SelectionError::HoldsExcluded { .. }
                | SelectionError::InsideExcluded { .. }
                | SelectionError::ChangesExcluded { .. }
        );
        assert!(is_about_the_exclusion, "{id}: {error}");
        let by_hand = Selection::preselected(&plan);
        let (mut by_hand, mut ticks) = (by_hand.clone(), Ticks::read(&plan, &by_hand));
        ticks.exclude(&plan, &mut by_hand, 1);
        assert!(!holds_the_command(&plan, &by_hand), "{id}");
        assert!(!ticks.holds(0), "{id}");
    }
}

#[test]
fn a_folder_that_a_command_may_also_change_is_chosen_alone() {
    let mut folder = build_folder(&ALSO_CHANGED, 1);
    folder.preselected = false;
    let plan = build_plan([build_command(), folder]);
    let selection = Selection::preselected(&plan);
    assert!(holds_the_command(&plan, &selection));
    let mut command = build_command();
    command.preselected = false;
    let plan = build_plan([command, build_folder(&ALSO_CHANGED, 1)]);
    let selection = Selection::preselected(&plan);
    assert!(!holds_the_command(&plan, &selection));
    assert!(selection.holds(&plan.items[1]));
}

#[test]
fn a_command_never_takes_a_folder_in_its_place_that_is_not_ticked() {
    let mut inside = build_folder(&["tool", "store", "deep"], 1);
    inside.preselected = false;
    let plan = build_plan([build_command(), inside]);
    assert!(!holds_the_command(&plan, &Selection::preselected(&plan)));
}

#[test]
fn a_folder_never_goes_with_what_only_a_program_may_clean() {
    for names in [&["tool"][..], &STORE] {
        let plan = build_plan([build_command(), build_folder(names, 1)]);
        let mut selection = Selection::preselected(&plan);
        assert!(!selection.holds(&plan.items[1]), "{names:?}");
        let error = selection.toggle(&plan, &names.join(">")).unwrap_err();
        let error = error.to_string();
        assert!(
            error.ends_with("which only its own program may clean"),
            "{error}"
        );
        let is_same_place = names == STORE;
        assert_eq!(!holds_the_command(&plan, &selection), is_same_place);
    }
}
