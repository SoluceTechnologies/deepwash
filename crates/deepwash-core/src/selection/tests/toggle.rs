use super::fixtures::*;
use crate::model::{Item, Selection, State};

#[test]
fn blocked_item_cannot_be_ticked_before_its_blockers() {
    let plan = build_chain_listed_backwards();
    let mut selection = Selection::default();
    let error = selection.toggle(&plan, "b").unwrap_err();
    assert_eq!(error, "label-b cannot be selected before label-a");
    assert!(!selection.contains("b"));
    assert_eq!(selection.toggle(&plan, "a"), Ok(true));
    assert_eq!(selection.toggle(&plan, "b"), Ok(true));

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
    assert_eq!(selection.toggle(&plan, "a"), Ok(false));
    assert_eq!(selection, Selection::default());
}

#[test]
fn toggle_explains_why_it_refuses() {
    let plan = build_plan([Item {
        label: "bad\x1bname".into(),
        state: State::Protected("it is\na system folder".into()),
        ..build_item("kept")
    }]);
    let mut selection = Selection::default();
    assert_eq!(
        selection.toggle(&plan, "kept").unwrap_err(),
        "bad\u{FFFD}name cannot be selected: it is\u{FFFD}a system folder"
    );
    assert_eq!(
        selection.toggle(&plan, "no\x1bpe").unwrap_err(),
        "no item with id no\u{FFFD}pe"
    );
}

#[test]
fn items_sharing_an_id_cannot_be_toggled() {
    let plan = build_plan([build_item("twin"), build_item("twin")]);
    let mut selection = Selection::default();
    assert_eq!(
        selection.toggle(&plan, "twin").unwrap_err(),
        "id twin is ambiguous: several items share it"
    );
    assert_eq!(selection, Selection::default());
}
