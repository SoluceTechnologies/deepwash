use std::collections::HashMap;

use super::fake_engine::{FakeEngine, describe_object};
use super::fixtures::Workshop;
use crate::journal::Outcome;
use crate::model::{DockerKind, Item};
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
