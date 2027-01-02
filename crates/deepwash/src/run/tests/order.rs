use deepwash_core::model::DockerKind::{BuildCache, Container, Image, Volume};
use deepwash_core::model::{Item, Size, Tool};

use super::fixtures::{describe_item, describe_object};
use crate::run::order::{put_biggest_groups_first, put_kinds_in_order};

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
    put_biggest_groups_first(&mut items);
    let ids = items.each_ref().map(|item| item.id.as_str());
    assert_eq!(ids, ["large", "small", "middle", "unknown"]);
}

#[test]
fn caches_are_ordered_by_family_then_by_rule_and_the_biggest_ones_come_first() {
    let describe = |rule: &str, name: &str, bytes: u64| Item {
        tool: Tool::Clean,
        group: format!("name of {rule}"),
        details: vec![("Rule".into(), rule.into())],
        size: Size::Exact(bytes),
        ..describe_item(name)
    };
    let mut items = [
        describe("slack-cache", "slack", 30),
        describe("npm-cache", "npm", 35),
        describe("chrome-cache", "small profile", 1),
        describe("pnpm-cache", "pnpm", 20),
        describe("chrome-cache", "large profile", 39),
    ];
    put_biggest_groups_first(&mut items);
    let ids = items.each_ref().map(|item| item.id.as_str());
    let expected = ["npm", "pnpm", "large profile", "small profile", "slack"];
    assert_eq!(ids, expected);
}

#[test]
fn a_folder_without_a_rule_comes_after_every_cache_however_large_it_is() {
    let describe = |id: &str, details: Vec<(String, String)>, bytes: u64| Item {
        tool: Tool::Clean,
        details,
        size: Size::Exact(bytes),
        ..describe_item(id)
    };
    let of_npm = vec![("Rule".into(), "npm-cache".into())];
    let mut items = [
        describe("unknown", Vec::new(), 900),
        describe("npm", of_npm, 1),
    ];
    put_biggest_groups_first(&mut items);
    let ids = items.each_ref().map(|item| item.id.as_str());
    assert_eq!(ids, ["npm", "unknown"]);
}

#[test]
fn kinds_follow_each_other_and_the_cache_keeps_the_order_of_the_plan() {
    let mut items = [
        describe_object(BuildCache, "Build cache", "older", 1),
        describe_object(BuildCache, "Build cache", "newer", 9),
        describe_object(Volume, "Anonymous volumes", "nameless", 90),
        describe_object(Volume, "Named volumes", "small", 1),
        describe_object(Volume, "Anonymous volumes", "another", 90),
        describe_object(Volume, "Named volumes", "large", 5),
        describe_object(Image, "Images", "image", 1),
        describe_object(Container, "Containers", "container", 1),
    ];
    put_kinds_in_order(&mut items);
    let ids = items.each_ref().map(|item| item.id.as_str());
    let expected = [
        "container",
        "image",
        "large",
        "small",
        "another",
        "nameless",
        "older",
        "newer",
    ];
    assert_eq!(ids, expected);
}
