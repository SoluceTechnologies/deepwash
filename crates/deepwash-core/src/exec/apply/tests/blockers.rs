use std::collections::HashMap;

use super::fake_engine::{FakeEngine, describe_object};
use super::fixtures::Workshop;
use crate::journal::Outcome;
use crate::model::{DockerKind, Item, Selection};
use crate::safety::LiveState;

fn list_chain() -> Workshop {
    let mut workshop = Workshop::new();
    let block_by = |blocker: &str, item: Item| Item {
        blocked_by: vec![blocker.into()],
        ..item
    };
    workshop.add_item(describe_object(DockerKind::Container, "web", &[]));
    workshop.add_item(block_by(
        "web",
        describe_object(DockerKind::Image, "sha256:1", &[]),
    ));
    workshop.add_item(block_by(
        "sha256:1",
        describe_object(DockerKind::Image, "sha256:2", &[]),
    ));
    workshop.add_item(describe_object(DockerKind::Network, "other", &[]));
    workshop
}

#[test]
fn what_a_kept_blocker_blocks_is_skipped_and_the_blocker_is_named() {
    let workshop = list_chain();
    let engine = FakeEngine {
        states: HashMap::from([("web".into(), LiveState::Running)]),
        ..FakeEngine::default()
    };
    let applied = workshop.apply_with_engine(&engine);
    assert!(applied.explain_skip("sha256:1").contains("'label of web'"));
    assert!(
        applied
            .explain_skip("sha256:2")
            .contains("'label of sha256:1'")
    );
    assert_eq!(engine.list_removals(), ["network other"]);
    assert_eq!(applied.list_started(), ["web", "other"]);
}

#[test]
fn everything_goes_when_each_blocker_went_first() {
    let applied = list_chain().apply_with_engine(&FakeEngine::default());
    assert_eq!(applied.report.removed, 4);
}

#[test]
fn a_kept_folder_blocks_too() {
    let mut workshop = Workshop::with_projects(&["app"]);
    workshop.add_item(Item {
        blocked_by: vec!["app".into()],
        ..describe_object(DockerKind::Network, "other", &[])
    });
    workshop.home.create_file("projects/app/target/.ssh/key");
    let engine = FakeEngine::default();
    let applied = workshop.apply_with_engine(&engine);
    assert!(applied.explain_skip("other").contains("'label of app'"));
    assert!(engine.list_calls().is_empty());
    assert!(matches!(applied.outcome("app"), Outcome::Skipped(_)));
}

#[test]
fn engine_objects_go_in_the_order_of_their_dependencies_whatever_the_plan_says() {
    let mut workshop = Workshop::new();
    for (kind, name, blocker) in [
        (DockerKind::BuildRecords, "records", None),
        (DockerKind::BuildCache, "cache", None),
        (DockerKind::Volume, "data", Some("web")),
        (DockerKind::Network, "backend", Some("web")),
        (DockerKind::Image, "sha256:base", Some("sha256:app")),
        (DockerKind::Image, "sha256:app", Some("web")),
        (DockerKind::Container, "web", None),
    ] {
        workshop.add_item(Item {
            blocked_by: blocker.into_iter().map(str::to_string).collect(),
            ..describe_object(kind, name, &[])
        });
    }
    let engine = FakeEngine::default();
    workshop.apply_with_engine(&engine);
    assert_eq!(
        engine.list_removals(),
        [
            "container web",
            "image sha256:app",
            "image sha256:base",
            "network backend",
            "volume data",
            "cache every unused record",
            "records all",
        ]
    );
}

#[test]
fn a_folder_waits_for_the_folders_that_block_it() {
    let mut workshop = Workshop::with_projects(&["last", "middle", "first", "other"]);
    workshop.plan.items[0].blocked_by = vec!["middle".into(), "other".into()];
    workshop.plan.items[1].blocked_by = vec!["first".into()];
    let applied = workshop.apply_everything();
    assert_eq!(applied.report.removed, 4);
}

#[test]
fn folders_that_block_each_other_all_stay() {
    let mut workshop = Workshop::with_projects(&["first", "second", "other"]);
    let selection = Selection::preselected(&workshop.plan);
    workshop.plan.items[0].blocked_by = vec!["second".into()];
    workshop.plan.items[1].blocked_by = vec!["first".into()];
    let applied = workshop.apply_selection(&selection, None, |_| {});
    for name in ["first", "second"] {
        assert!(applied.explain_skip(name).contains("must go first"));
        assert!(workshop.target(name).exists());
    }
    assert_eq!(*applied.outcome("other"), Outcome::Removed);
}
