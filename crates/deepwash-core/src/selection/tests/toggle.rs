use super::fixtures::*;
use crate::model::{Item, Selection, SelectionError, State};

#[test]
fn blocked_item_cannot_be_ticked_before_its_blockers() {
    let plan = build_chain_listed_backwards();
    let mut selection = Selection::default();
    let error = selection.toggle(&plan, "image").unwrap_err();
    assert_eq!(
        error,
        build_blocked_error("label-image", &["label-container"])
    );
    assert!(list_ticked_ids(&selection).is_empty());
    assert_eq!(selection.toggle(&plan, "container"), Ok(true));
    assert_eq!(selection.toggle(&plan, "image"), Ok(true));

    let never_tickable = build_never_tickable_plan();
    for item in &never_tickable.items {
        assert!(
            selection.toggle(&never_tickable, &item.id).is_err(),
            "{}",
            item.id
        );
    }
}

#[test]
fn unticking_a_blocker_unticks_the_blocked_item() {
    let plan = build_chain_listed_backwards();
    let mut selection = Selection::default();
    selection.select_all(&plan);
    assert_eq!(selection.toggle(&plan, "container"), Ok(false));
    assert_eq!(selection, Selection::default());
}

#[test]
fn toggle_explains_why_it_refuses() {
    let plan = build_plan([Item {
        label: "bad\x1bname".into(),
        state: State::Protected("it is\na system folder".into()),
        ..build_item("system-network")
    }]);
    let mut selection = Selection::default();
    assert_eq!(
        selection.toggle(&plan, "system-network"),
        Err(SelectionError::Unavailable {
            label: "bad\u{FFFD}name".into(),
            reason: "it is\u{FFFD}a system folder".into(),
        })
    );
    assert_eq!(
        selection.toggle(&plan, "no\x1bpe"),
        Err(SelectionError::UnknownId {
            id: "no\u{FFFD}pe".into()
        })
    );
}

#[test]
fn items_sharing_an_id_cannot_be_toggled() {
    let plan = build_plan([
        build_item("duplicated-image"),
        build_item("duplicated-image"),
    ]);
    let mut selection = Selection::default();
    assert_eq!(
        selection.toggle(&plan, "duplicated-image"),
        Err(SelectionError::SharedId {
            id: "duplicated-image".into()
        })
    );
    assert_eq!(selection, Selection::default());
}

#[test]
fn item_with_two_blockers_needs_both_ticked() {
    let plan = build_plan([
        build_item("first-container"),
        build_item("second-container"),
        Item {
            blocked_by: to_ids(&["first-container", "second-container"]),
            ..build_item("image")
        },
    ]);
    let mut selection = Selection::default();
    selection.toggle(&plan, "first-container").unwrap();
    assert_eq!(
        selection.toggle(&plan, "image"),
        Err(build_blocked_error(
            "label-image",
            &["label-second-container"]
        ))
    );

    selection.toggle(&plan, "second-container").unwrap();
    assert_eq!(selection.toggle(&plan, "image"), Ok(true));
    assert_eq!(
        list_ticked_ids(&selection),
        ["first-container", "image", "second-container"]
    );

    assert_eq!(selection.toggle(&plan, "first-container"), Ok(false));
    assert_eq!(list_ticked_ids(&selection), ["second-container"]);
}

#[test]
fn unticking_the_middle_of_a_chain_keeps_the_other_ticks() {
    let mut plan = build_chain_listed_backwards();
    plan.items.push(build_item("build-cache"));
    let mut selection = Selection::default();
    selection.select_all(&plan);
    assert_eq!(selection.toggle(&plan, "image"), Ok(false));
    assert_eq!(list_ticked_ids(&selection), ["build-cache", "container"]);
}
