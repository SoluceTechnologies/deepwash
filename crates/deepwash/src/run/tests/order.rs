use deepwash_core::model::{Item, Size};

use super::fixtures::describe_item;
use crate::run::order::put_biggest_projects_first;

#[test]
fn projects_stay_together_and_the_biggest_ones_come_first() {
    let describe = |id: &str, project: &str, size: Size| Item {
        group: project.into(),
        size,
        ..describe_item(id)
    };
    let mut items = [
        describe("unknown", "empty", Size::Unknown),
        describe("middle", "single", Size::Exact(50)),
        describe("small", "double", Size::Exact(20)),
        describe("large", "double", Size::AtLeast(40)),
    ];
    put_biggest_projects_first(&mut items);
    let ids = items.each_ref().map(|item| item.id.as_str());
    assert_eq!(ids, ["large", "small", "middle", "unknown"]);
}
