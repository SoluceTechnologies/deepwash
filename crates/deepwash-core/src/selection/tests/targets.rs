use super::fixtures::*;
use crate::model::{Item, Plan, Selection, Size, Target};

fn build_plan_with_another_target() -> Plan {
    build_plan([
        Item {
            target: build_item("something else").target,
            size: Size::Exact(1_000),
            ..build_item("image")
        },
        build_item("build-cache"),
    ])
}

#[test]
fn a_tick_belongs_to_the_target_that_was_shown() {
    let shown = build_plan([build_item("image"), build_item("build-cache")]);
    let mut selection = Selection::default();
    selection.toggle(&shown, "image").unwrap();
    let changed = build_plan_with_another_target();

    assert!(selection.holds(&shown.items[0]));
    assert!(!selection.holds(&changed.items[0]));
    assert_eq!(selection.total(&changed), Size::Exact(0));

    selection.toggle(&changed, "build-cache").unwrap();
    assert_eq!(list_ticked_ids(&selection), ["build-cache"]);
}

#[test]
fn an_item_whose_target_changed_can_be_ticked_again() {
    let shown = build_plan([build_item("image")]);
    let mut selection = Selection::default();
    selection.toggle(&shown, "image").unwrap();
    let changed = build_plan_with_another_target();
    assert_eq!(selection.toggle(&changed, "image"), Ok(true));
    assert!(selection.holds(&changed.items[0]));
}

#[test]
fn the_order_of_the_names_of_an_image_does_not_change_what_was_ticked() {
    let list_image = |names: [&str; 2]| {
        let mut image = build_item("image");
        let Target::Docker { refs, .. } = &mut image.target else {
            panic!("not an engine object");
        };
        *refs = names.into_iter().map(str::to_string).collect();
        build_plan([image])
    };
    let mut selection = Selection::default();
    let shown = list_image(["app:1", "app:latest"]);
    selection.toggle(&shown, "image").unwrap();
    assert!(selection.holds(&list_image(["app:latest", "app:1"]).items[0]));
    assert!(!selection.holds(&list_image(["app:latest", "app:2"]).items[0]));
}
