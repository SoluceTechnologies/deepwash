use super::fixtures::*;
use crate::model::{Item, Selection, SelectionError, State};

#[test]
fn unknown_id_in_select_flag_is_an_error() {
    let plan = build_plan([
        build_item("container"),
        build_preselected_item("dangling-image"),
    ]);
    let mut selection = Selection::preselected(&plan);
    let before = selection.clone();
    for (select, exclude) in [
        (&["container", "missing-image"][..], &[][..]),
        (&["container"], &["missing-image"]),
    ] {
        let error = selection
            .apply_flags(&plan, &to_ids(select), &to_ids(exclude))
            .unwrap_err();
        assert_eq!(
            error,
            SelectionError::UnknownId {
                id: "missing-image".into()
            }
        );
        assert_eq!(selection, before);
    }
}

#[test]
fn protected_item_cannot_be_selected_by_flag() {
    let plan = build_plan([
        build_item("container"),
        Item {
            state: State::Protected("system".into()),
            ..build_item("system-network")
        },
    ]);
    let mut selection = Selection::default();
    let error = selection
        .apply_flags(&plan, &to_ids(&["container", "system-network"]), &[])
        .unwrap_err();
    assert_eq!(
        error,
        SelectionError::Unavailable {
            label: "label-system-network".into(),
            reason: "system".into(),
        }
    );
    assert_eq!(selection, Selection::default());
}

#[test]
fn select_flags_work_in_any_order() {
    for select in [
        ["container", "image", "base-image"],
        ["base-image", "image", "container"],
        ["image", "base-image", "container"],
    ] {
        let mut selection = Selection::default();
        selection
            .apply_flags(&build_chain_listed_backwards(), &to_ids(&select), &[])
            .unwrap();
        assert_eq!(
            list_ticked_ids(&selection),
            ["base-image", "container", "image"]
        );
    }
}

#[test]
fn select_flag_without_its_blocker_is_an_error() {
    let mut selection = Selection::default();
    for (select, exclude) in [
        (&["image"][..], &[][..]),
        (&["container", "image"], &["container"]),
    ] {
        let error = selection
            .apply_flags(
                &build_chain_listed_backwards(),
                &to_ids(select),
                &to_ids(exclude),
            )
            .unwrap_err();
        assert_eq!(
            error,
            build_blocked_error("label-image", &["label-container"])
        );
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
        build_preselected_item("container"),
        Item {
            blocked_by: to_ids(&["container"]),
            ..build_preselected_item("image")
        },
        Item {
            state: State::Protected("system".into()),
            ..build_item("system-network")
        },
    ]);
    let mut selection = Selection::preselected(&plan);
    selection
        .apply_flags(
            &plan,
            &to_ids(&["system-network"]),
            &to_ids(&["system-network", "container"]),
        )
        .unwrap();
    assert!(list_ticked_ids(&selection).is_empty());
}

#[test]
fn items_sharing_an_id_cannot_be_selected_or_excluded_by_flag() {
    let plan = build_plan([
        build_item("duplicated-image"),
        build_item("duplicated-image"),
        build_item("container"),
    ]);
    let shared = to_ids(&["duplicated-image"]);
    for (select, exclude) in [(&shared[..], &[][..]), (&[][..], &shared[..])] {
        let mut selection = Selection::default();
        let error = selection.apply_flags(&plan, select, exclude).unwrap_err();
        assert_eq!(
            error,
            SelectionError::SharedId {
                id: "duplicated-image".into()
            }
        );
        assert_eq!(selection, Selection::default());
    }
}

#[test]
fn exclude_keeps_unrelated_ticks() {
    let plan = build_plan([
        build_preselected_item("container"),
        Item {
            blocked_by: to_ids(&["container"]),
            ..build_preselected_item("image")
        },
        build_preselected_item("build-cache"),
    ]);
    let mut selection = Selection::preselected(&plan);
    selection
        .apply_flags(&plan, &[], &to_ids(&["container"]))
        .unwrap();
    assert_eq!(list_ticked_ids(&selection), ["build-cache"]);
}
