use std::collections::HashMap;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use super::fake_engine::{FakeEngine, describe_cache, describe_object, list_objects};
use super::fixtures::Workshop;
use crate::journal::Outcome;
use crate::model::{CacheLimit, DockerKind, Item, Size};
use crate::providers::docker::plan::tests::fixtures::now;
use crate::safety::LiveState;

const ONE_HOUR: Duration = Duration::from_secs(3_600);
const SEVEN_DAYS: Duration = Duration::from_secs(7 * 86_400);
const NINE_DAYS_AFTER_1970: Duration = Duration::from_secs(9 * 86_400);

fn limit_to(moment: SystemTime) -> Option<CacheLimit> {
    let shown_age = SEVEN_DAYS;
    Some(CacheLimit::UnusedSince { moment, shown_age })
}

fn describe_old_limit() -> Option<CacheLimit> {
    limit_to(UNIX_EPOCH + NINE_DAYS_AFTER_1970)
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
            "uses",
            "find sha256:1",
            "image sha256:1",
            "network backend",
            "find data",
            "volume data",
            "cache every unused record",
        ]
    );
    assert_eq!(applied.report.removed, 6);
    assert_eq!(applied.report.freed, Size::Estimated(5 * 100 + 1_234));
    assert_eq!(applied.report.free_space_gain, None);
    assert_eq!(workshop.read_journal().lines().count(), 12);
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
    assert_eq!(applied.report.freed, Size::Exact(200));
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
        [
            "uses",
            "find app:1",
            "image app:1",
            "find app:latest",
            "image app:latest",
            "find sha256:2",
            "image sha256:2",
        ]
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
    assert_eq!(applied.outcomes["sha256:1"].1, Size::Unknown);
    assert_eq!(engine.list_removals(), ["image app:1", "image app:2"]);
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
fn an_object_of_another_engine_stays_and_no_engine_is_asked_about_it() {
    for kind in [
        DockerKind::Container,
        DockerKind::Image,
        DockerKind::Network,
        DockerKind::Volume,
        DockerKind::BuildCache,
    ] {
        let workshop = list_objects(&[(kind, "object")]);
        let engine = FakeEngine {
            address: Some("other\u{1b}".into()),
            ..FakeEngine::default()
        };
        let applied = workshop.apply_with_engine(&engine);
        let reason = applied.explain_skip("object");
        assert!(reason.contains("'local'"), "{kind:?}: {reason}");
        assert!(reason.contains("'other\u{fffd}'"), "{kind:?}: {reason}");
        assert!(engine.list_calls().is_empty(), "{kind:?}");
        assert_eq!(applied.report.freed, Size::Exact(0));
    }
}

#[test]
fn each_row_of_the_cache_goes_with_its_own_age_and_the_older_one_first() {
    let mut workshop = Workshop::new();
    workshop.add_item(Item {
        blocked_by: vec!["older".into()],
        ..describe_cache("newer", Some(CacheLimit::EveryUnusedRecord))
    });
    workshop.add_item(describe_cache("older", describe_old_limit()));
    let engine = FakeEngine::default();
    let applied = workshop.apply_with_engine(&engine);
    assert_eq!(
        engine.list_calls(),
        [
            "time",
            "cache unused since 1970-01-10 00:00 UTC",
            "cache every unused record"
        ]
    );
    assert_eq!(applied.report.removed, 2);
}

#[test]
fn the_newer_cache_stays_when_the_older_one_was_not_removed() {
    let mut workshop = Workshop::new();
    workshop.add_item(describe_cache("older", describe_old_limit()));
    workshop.add_item(Item {
        blocked_by: vec!["older".into()],
        ..describe_cache("newer", Some(CacheLimit::EveryUnusedRecord))
    });
    let engine = FakeEngine {
        refused: vec!["unused since 1970-01-10 00:00 UTC".into()],
        ..FakeEngine::default()
    };
    let applied = workshop.apply_with_engine(&engine);
    assert!(applied.explain_skip("newer").contains("must go first"));
    assert_eq!(
        engine.list_removals(),
        ["cache unused since 1970-01-10 00:00 UTC"]
    );
}

#[test]
fn a_cache_without_an_age_stays_whatever_the_settings_say() {
    refuse_cache_with(None, &FakeEngine::default());
}

#[test]
fn a_clock_of_the_engine_that_went_back_beyond_the_limit_keeps_the_cache() {
    let limit = limit_to(now() + ONE_HOUR);
    refuse_cache_with(limit, &FakeEngine::default());
}

#[test]
fn a_clock_of_the_engine_set_back_since_the_scan_keeps_records_that_were_shown_as_newer() {
    let limit = limit_to(now() - SEVEN_DAYS + ONE_HOUR);
    refuse_cache_with(limit, &FakeEngine::default());
}

#[test]
fn an_engine_that_hides_its_time_keeps_every_row_that_depends_on_an_age() {
    let hides_its_time = || FakeEngine {
        hides_its_time: true,
        ..FakeEngine::default()
    };
    refuse_cache_with(describe_old_limit(), &hides_its_time());
    let mut workshop = Workshop::new();
    workshop.add_item(describe_cache("newer", Some(CacheLimit::EveryUnusedRecord)));
    let applied = workshop.apply_with_engine(&hides_its_time());
    assert_eq!(applied.report.removed, 1);
}

fn refuse_cache_with(limit: Option<CacheLimit>, engine: &FakeEngine) {
    let mut workshop = Workshop::new();
    workshop.add_item(describe_cache("cache", limit));
    let applied = workshop.apply_with_engine(engine);
    assert!(applied.explain_skip("cache").contains("cannot be told"));
    assert!(engine.list_removals().is_empty());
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
