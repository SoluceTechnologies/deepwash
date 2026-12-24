use std::collections::HashMap;

use super::fake_engine::{FakeEngine, TAGGED_IMAGE, describe_object, list_objects};
use super::fixtures::Workshop;
use crate::model::{DockerKind, Size};

const TAGS: [&str; 3] = ["app:1", "app:2", "app:3"];

fn list_tagged_image() -> Workshop {
    let mut workshop = Workshop::new();
    workshop.add_item(describe_object(DockerKind::Image, TAGGED_IMAGE, &TAGS));
    workshop
}

fn give_to_another_image(name: &str) -> FakeEngine {
    FakeEngine {
        image_of_name: HashMap::from([(name.into(), "sha256:new".into())]),
        ..FakeEngine::default()
    }
}

#[test]
fn a_name_that_moved_to_a_newer_image_keeps_both_images() {
    let engine = give_to_another_image("app:1");
    let applied = list_tagged_image().apply_with_engine(&engine);
    let reason = applied.explain_skip(TAGGED_IMAGE);
    assert!(reason.contains("'app:1'"), "{reason}");
    assert!(reason.contains("no longer what the scan found"), "{reason}");
    assert!(engine.list_removals().is_empty());
}

#[test]
fn each_name_is_checked_right_before_its_own_removal() {
    let engine = give_to_another_image("app:2");
    let applied = list_tagged_image().apply_with_engine(&engine);
    let reason = applied.explain_failure(TAGGED_IMAGE);
    assert!(reason.contains("names 'app:1' of the image"), "{reason}");
    assert!(reason.contains("stopped at its name 'app:2'"), "{reason}");
    assert!(reason.contains("not known whether the image"), "{reason}");
    assert_eq!(
        engine.list_calls(),
        ["uses", "find app:1", "image app:1", "find app:2"]
    );
}

#[test]
fn an_image_that_goes_whole_with_one_name_is_removed_whatever_its_other_names_answer() {
    let engine = FakeEngine {
        whole_image_goes_with: Some("app:2".into()),
        gone: vec!["app:3".into()],
        ..FakeEngine::default()
    };
    let applied = list_tagged_image().apply_with_engine(&engine);
    assert_eq!(applied.report.removed, 1);
    assert_eq!(applied.report.freed, Size::Exact(100));
    assert_eq!(engine.list_removals(), ["image app:1", "image app:2"]);
}

#[test]
fn a_name_that_is_gone_skips_the_image() {
    let engine = FakeEngine {
        gone: vec!["app:1".into()],
        ..FakeEngine::default()
    };
    let applied = list_tagged_image().apply_with_engine(&engine);
    let reason = applied.explain_skip(TAGGED_IMAGE);
    assert!(reason.contains("no longer exists"), "{reason}");
    assert!(engine.list_removals().is_empty());
}

#[test]
fn an_image_without_a_name_that_got_one_since_the_scan_stays() {
    let workshop = list_objects(&[(DockerKind::Image, "sha256:2")]);
    let engine = FakeEngine {
        new_tags: vec!["precious:1".into()],
        ..FakeEngine::default()
    };
    let applied = workshop.apply_with_engine(&engine);
    let reason = applied.explain_skip("sha256:2");
    assert!(reason.contains("no longer what the scan found"), "{reason}");
    assert!(engine.list_removals().is_empty());
}

#[test]
fn a_volume_created_again_under_the_same_name_stays() {
    let workshop = list_objects(&[(DockerKind::Volume, "data")]);
    for (created, expected) in [
        (
            Some("2026-12-23T10:00:00Z"),
            "no longer what the scan found",
        ),
        (None, "no usable state"),
    ] {
        let created = created.map(str::to_string);
        let engine = FakeEngine {
            creation_of_volume: HashMap::from([("data".into(), created)]),
            ..FakeEngine::default()
        };
        let applied = workshop.apply_with_engine(&engine);
        let reason = applied.explain_skip("data");
        assert!(reason.contains(expected), "{reason}");
        assert!(engine.list_removals().is_empty());
    }
}

#[test]
fn a_volume_that_is_gone_is_skipped() {
    let workshop = list_objects(&[(DockerKind::Volume, "data")]);
    let engine = FakeEngine {
        gone: vec!["data".into()],
        ..FakeEngine::default()
    };
    let applied = workshop.apply_with_engine(&engine);
    assert!(applied.explain_skip("data").contains("no longer exists"));
    assert!(engine.list_removals().is_empty());
}

#[test]
fn an_image_that_gained_a_name_since_the_scan_keeps_every_name() {
    let list_tags = |names: &[&str]| names.iter().map(ToString::to_string).collect();
    let engine = FakeEngine {
        new_tags: list_tags(&["app:3", "app:new", "app:1", "app:2"]),
        ..FakeEngine::default()
    };
    let applied = list_tagged_image().apply_with_engine(&engine);
    let reason = applied.explain_skip(TAGGED_IMAGE);
    assert!(reason.contains("no longer what the scan found"), "{reason}");
    assert_eq!(applied.report.freed, Size::Exact(0));
    assert!(engine.list_removals().is_empty());

    let engine = FakeEngine {
        new_tags: list_tags(&["app:3", "app:2", "app:1"]),
        ..FakeEngine::default()
    };
    let applied = list_tagged_image().apply_with_engine(&engine);
    assert_eq!(applied.report.removed, 1);
}
