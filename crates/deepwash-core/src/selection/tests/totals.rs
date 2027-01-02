use super::fixtures::*;
use crate::model::{Item, Selection, Size};

#[test]
fn total_sums_ticked_items() {
    let plan = build_plan([
        Item {
            size: Size::Unknown,
            ..build_item("unknown-size")
        },
        Item {
            size: Size::Unknown,
            ..build_item("other-unknown-size")
        },
        Item {
            size: Size::Exact(5),
            ..build_item("five-bytes")
        },
    ]);
    let mut selection = Selection::default();
    assert_eq!(selection.total(&plan), Size::Exact(0));
    selection.toggle(&plan, "unknown-size").unwrap();
    selection.toggle(&plan, "other-unknown-size").unwrap();
    assert_eq!(selection.total(&plan), Size::Unknown);
    selection.toggle(&plan, "five-bytes").unwrap();
    assert_eq!(selection.total(&plan), Size::AtLeast(5));
}
