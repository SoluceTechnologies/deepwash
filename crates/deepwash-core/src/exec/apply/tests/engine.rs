use std::cell::RefCell;
use std::collections::HashMap;
use std::time::Duration;

use super::fixtures::Workshop;
use crate::exec::{EngineError, EngineOps};
use crate::journal::Outcome;
use crate::model::{DockerKind, Item, Size, Target};
use crate::safety::LiveState;
use crate::safety::tests::fixtures::describe_engine_object;

#[derive(Default)]
struct FakeEngine {
    states: HashMap<String, LiveState>,
    refused: Vec<String>,
    calls: RefCell<Vec<String>>,
}

impl FakeEngine {
    fn answer(&self, call: &str, name: &str) -> Result<(), EngineError> {
        self.calls.borrow_mut().push(format!("{call} {name}"));
        if self.refused.iter().any(|refused| refused == name) {
            return Err(EngineError::Refused {
                message: format!("{name} is in\u{1b} use"),
            });
        }
        Ok(())
    }

    fn list_calls(&self) -> Vec<String> {
        self.calls.borrow().clone()
    }
}

impl EngineOps for FakeEngine {
    fn container_state(&self, id: &str) -> Result<LiveState, EngineError> {
        self.answer("state", id)?;
        Ok(self.states.get(id).copied().unwrap_or(LiveState::Stopped))
    }

    fn remove_container(&self, id: &str, force: bool) -> Result<(), EngineError> {
        assert!(!force, "a removal is never forced");
        self.answer("container", id)
    }

    fn remove_image_ref(&self, reference: &str) -> Result<(), EngineError> {
        self.answer("image", reference)
    }

    fn remove_volume(&self, name: &str) -> Result<(), EngineError> {
        self.answer("volume", name)
    }

    fn remove_network(&self, id: &str) -> Result<(), EngineError> {
        self.answer("network", id)
    }

    fn prune_cache(&self, unused_for: Duration) -> Result<u64, EngineError> {
        let days = unused_for.as_secs() / 86_400;
        self.answer("cache", &format!("unused for {days} days"))?;
        Ok(1_234)
    }

    fn remove_build_records(&self) -> Result<(), EngineError> {
        self.answer("records", "all")
    }
}

fn describe_object(kind: DockerKind, name: &str, references: &[&str]) -> Item {
    Item {
        id: name.into(),
        size: Size::Exact(100),
        target: Target::Docker {
            engine: "local".into(),
            kind,
            id: name.into(),
            refs: references.iter().map(ToString::to_string).collect(),
        },
        ..describe_engine_object(kind)
    }
}

fn list_objects(objects: &[(DockerKind, &str)]) -> Workshop {
    let mut workshop = Workshop::new();
    for (kind, name) in objects {
        workshop.add_item(describe_object(*kind, name, &[]));
    }
    workshop
}

#[test]
fn objects_go_one_by_one_in_the_order_of_the_plan() {
    let workshop = list_objects(&[
        (DockerKind::Container, "web"),
        (DockerKind::Container, "database"),
        (DockerKind::Image, "sha256:1"),
        (DockerKind::Network, "backend"),
        (DockerKind::Volume, "data"),
        (DockerKind::BuildCache, "cache"),
        (DockerKind::BuildRecords, "records"),
    ]);
    let engine = FakeEngine::default();
    let applied = workshop.apply_with_engine(&engine);
    assert_eq!(
        engine.list_calls(),
        [
            "state web",
            "container web",
            "state database",
            "container database",
            "image sha256:1",
            "network backend",
            "volume data",
            "cache unused for 7 days",
            "records all",
        ]
    );
    assert_eq!(applied.report.removed, 7);
    assert_eq!(applied.report.reported_bytes, 6 * 100 + 1_234);
    assert_eq!(applied.report.free_space_gain, None);
    assert_eq!(workshop.read_journal().lines().count(), 14);
}

#[test]
fn restarted_container_is_skipped_and_the_rest_continues() {
    let workshop = list_objects(&[
        (DockerKind::Container, "restarted"),
        (DockerKind::Container, "stopped"),
    ]);
    let engine = FakeEngine {
        states: HashMap::from([("restarted".into(), LiveState::Running)]),
        ..FakeEngine::default()
    };
    let applied = workshop.apply_with_engine(&engine);
    assert!(applied.explain_skip("restarted").contains("is running"));
    assert_eq!(*applied.outcome("stopped"), Outcome::Removed);
    assert!(!engine.list_calls().contains(&"container restarted".into()));
}

#[test]
fn a_container_whose_state_is_not_known_stays() {
    let workshop = list_objects(&[(DockerKind::Container, "web")]);
    let engine = FakeEngine {
        refused: vec!["web".into()],
        ..FakeEngine::default()
    };
    let applied = workshop.apply_with_engine(&engine);
    assert!(applied.explain_failure("web").contains("in\u{fffd} use"));
    assert_eq!(engine.list_calls(), ["state web"]);
}

#[test]
fn one_refused_object_does_not_stop_the_others() {
    let workshop = list_objects(&[
        (DockerKind::Volume, "first"),
        (DockerKind::Volume, "used"),
        (DockerKind::Volume, "last"),
    ]);
    let engine = FakeEngine {
        refused: vec!["used".into()],
        ..FakeEngine::default()
    };
    let applied = workshop.apply_with_engine(&engine);
    assert_eq!((applied.report.removed, applied.report.failed), (2, 1));
    assert_eq!(applied.report.reported_bytes, 200);
}

#[test]
fn every_tag_of_an_image_is_removed_and_an_image_without_tag_goes_by_identifier() {
    let mut workshop = Workshop::new();
    let tags = ["app:1", "app:latest"];
    workshop.add_item(describe_object(DockerKind::Image, "sha256:1", &tags));
    workshop.add_item(describe_object(DockerKind::Image, "sha256:2", &[]));
    let engine = FakeEngine::default();
    workshop.apply_with_engine(&engine);
    assert_eq!(
        engine.list_calls(),
        ["image app:1", "image app:latest", "image sha256:2"]
    );
}

#[test]
fn an_image_that_lost_only_some_tags_is_a_failure_that_says_so() {
    let mut workshop = Workshop::new();
    let tags = ["app:1", "app:2", "app:3"];
    workshop.add_item(describe_object(DockerKind::Image, "sha256:1", &tags));
    let engine = FakeEngine {
        refused: vec!["app:2".into()],
        ..FakeEngine::default()
    };
    let applied = workshop.apply_with_engine(&engine);
    let reason = applied.explain_failure("sha256:1");
    assert!(
        reason.contains("part of") && reason.contains("app:2"),
        "{reason}"
    );
    assert_eq!(applied.report.reported_bytes, 0);
    assert_eq!(engine.list_calls(), ["image app:1", "image app:2"]);
}

#[test]
fn without_an_engine_container_objects_fail_and_folders_still_go() {
    let mut workshop = Workshop::with_projects(&["app"]);
    workshop.add_item(describe_object(DockerKind::Image, "sha256:1", &[]));
    let applied = workshop.apply_everything();
    assert!(
        applied
            .explain_failure("sha256:1")
            .contains("container engine")
    );
    assert_eq!(*applied.outcome("app"), Outcome::Removed);
}

#[test]
fn the_age_of_the_cache_comes_from_the_settings() {
    let mut workshop = list_objects(&[(DockerKind::BuildCache, "cache")]);
    workshop.loaded.config.cache_days = 30;
    let engine = FakeEngine::default();
    workshop.apply_with_engine(&engine);
    assert_eq!(engine.list_calls(), ["cache unused for 30 days"]);
}

#[test]
fn a_cancelled_run_asks_nothing_to_the_engine() {
    let workshop = list_objects(&[(DockerKind::Container, "web")]);
    workshop.cancel.cancel();
    let engine = FakeEngine::default();
    let applied = workshop.apply_with_engine(&engine);
    assert!(applied.report.cancelled);
    assert!(engine.list_calls().is_empty());
}
