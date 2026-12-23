use super::fixtures::*;
use crate::model::{Item, Selection, SelectionError, State};

#[test]
fn unknown_id_in_select_flag_is_an_error() {
    let plan = build_plan([build_item("a"), build_preselected_item("preselected")]);
    let mut selection = Selection::preselected(&plan);
    let before = selection.clone();
    for (select, exclude) in [(&["a", "nope"][..], &[][..]), (&["a"], &["nope"])] {
        let error = selection
            .apply_flags(&plan, &to_ids(select), &to_ids(exclude))
            .unwrap_err();
        assert_eq!(error, SelectionError::UnknownId { id: "nope".into() });
        assert_eq!(selection, before);
    }
}

#[test]
fn protected_item_cannot_be_selected_by_flag() {
    let plan = build_plan([
        build_item("a"),
        Item {
            state: State::Protected("system".into()),
            ..build_item("kept")
        },
    ]);
    let mut selection = Selection::default();
    let error = selection
        .apply_flags(&plan, &to_ids(&["a", "kept"]), &[])
        .unwrap_err();
    assert_eq!(
        error,
        SelectionError::Unavailable {
            label: "label-kept".into(),
            reason: "system".into(),
        }
    );
    assert_eq!(selection, Selection::default());
}

#[test]
fn select_flags_work_in_any_order() {
    for select in [["a", "b", "c"], ["c", "b", "a"], ["b", "c", "a"]] {
        let mut selection = Selection::default();
        selection
            .apply_flags(&build_chain_listed_backwards(), &to_ids(&select), &[])
            .unwrap();
        assert_eq!(list_ticked_ids(&selection), ["a", "b", "c"]);
    }
}

#[test]
fn select_flag_without_its_blocker_is_an_error() {
    let mut selection = Selection::default();
    for (select, exclude) in [(&["b"][..], &[][..]), (&["a", "b"], &["a"])] {
        let error = selection
            .apply_flags(
                &build_chain_listed_backwards(),
                &to_ids(select),
                &to_ids(exclude),
            )
            .unwrap_err();
        assert_eq!(error, build_blocked_error("label-b", &["label-a"]));
        assert_eq!(selection, Selection::default());
    }
    assert!(
        selection
            .apply_flags(
                &build_never_tickable_plan(),
                &to_ids(&["in-cycle", "also-in-cycle"]),
                &[]
            )
            .is_err()
    );
    assert_eq!(selection, Selection::default());
}

#[test]
fn exclude_wins_and_cascades() {
    let plan = build_plan([
        build_preselected_item("a"),
        Item {
            blocked_by: to_ids(&["a"]),
            ..build_preselected_item("b")
        },
        Item {
            state: State::Protected("system".into()),
            ..build_item("kept")
        },
    ]);
    let mut selection = Selection::preselected(&plan);
    selection
        .apply_flags(&plan, &to_ids(&["kept"]), &to_ids(&["kept", "a"]))
        .unwrap();
    assert_eq!(selection, Selection::default());
}

#[test]
fn items_sharing_an_id_cannot_be_selected_or_excluded_by_flag() {
    let plan = build_plan([build_item("twin"), build_item("twin"), build_item("a")]);
    let shared = to_ids(&["twin"]);
    for (select, exclude) in [(&shared[..], &[][..]), (&[][..], &shared[..])] {
        let mut selection = Selection::default();
        let error = selection.apply_flags(&plan, select, exclude).unwrap_err();
        assert_eq!(error, SelectionError::SharedId { id: "twin".into() });
        assert_eq!(selection, Selection::default());
    }
}

#[test]
fn exclude_keeps_unrelated_ticks() {
    let plan = build_plan([
        build_preselected_item("a"),
        Item {
            blocked_by: to_ids(&["a"]),
            ..build_preselected_item("b")
        },
        build_preselected_item("unrelated"),
    ]);
    let mut selection = Selection::preselected(&plan);
    selection.apply_flags(&plan, &[], &to_ids(&["a"])).unwrap();
    assert_eq!(list_ticked_ids(&selection), ["unrelated"]);
}
