use std::num::NonZeroU64;
use std::time::{Duration, UNIX_EPOCH};

use super::fixtures::{clear_cache, clear_object, clear_running_container, start_connected};
use crate::exec::{EngineError, EngineOps};
use crate::model::{CacheAge, CacheLimit, DockerKind};
use crate::providers::docker::Engine;

const EVERY_KIND: [DockerKind; 5] = [
    DockerKind::Container,
    DockerKind::Image,
    DockerKind::Network,
    DockerKind::Volume,
    DockerKind::BuildCache,
];

fn assert_not_cleared<Answer: std::fmt::Debug>(answer: Result<Answer, EngineError>) {
    let error = answer.unwrap_err();
    assert!(matches!(error, EngineError::NotCleared { .. }), "{error}");
}

fn try_every_removal(engine: &Engine, cleared_by: &Engine, cleared_kind: DockerKind) {
    let cleared = clear_object(cleared_by, cleared_kind, "data");
    let is_same_engine = std::ptr::eq(engine, cleared_by);
    for kind in EVERY_KIND {
        if is_same_engine && kind == cleared_kind {
            continue;
        }
        match kind {
            DockerKind::Container => assert_not_cleared(engine.remove_container(&cleared)),
            DockerKind::Image => assert_not_cleared(engine.remove_image_ref(&cleared, "data")),
            DockerKind::Network => assert_not_cleared(engine.remove_network(&cleared)),
            DockerKind::Volume => assert_not_cleared(engine.remove_volume(&cleared)),
            DockerKind::BuildCache => {
                assert_not_cleared(engine.prune_cache(&cleared, CacheAge::EveryAge));
            }
        }
    }
}

#[test]
fn a_clearance_only_serves_its_own_kind_and_its_own_engine() {
    let (server, engine) = start_connected("1.57");
    let (_other_server, other_engine) = start_connected("1.57");
    for kind in EVERY_KIND {
        try_every_removal(&engine, &engine, kind);
        try_every_removal(&engine, &other_engine, kind);
    }
    assert!(server.list_changes().is_empty());
}

#[test]
fn a_permit_to_force_only_serves_its_own_engine() {
    let (server, engine) = start_connected("1.57");
    let (_other_server, other_engine) = start_connected("1.57");
    let cleared = clear_running_container(&other_engine);
    assert_not_cleared(engine.remove_running_container(&cleared));
    assert!(server.list_changes().is_empty());
}

#[test]
fn nothing_is_forced_without_a_permit() {
    let (server, engine) = start_connected("1.57");
    for kind in EVERY_KIND {
        let cleared = clear_object(&engine, kind, "one");
        assert_not_cleared(engine.remove_running_container(&cleared));
    }
    assert!(server.list_changes().is_empty());
}

#[test]
fn only_a_name_that_was_cleared_is_taken_from_an_image() {
    let (server, engine) = start_connected("1.57");
    let cleared = clear_object(&engine, DockerKind::Image, "sha256:1");
    assert_not_cleared(engine.remove_image_ref(&cleared, "app:1"));
    assert!(server.list_changes().is_empty());
}

#[test]
fn the_cache_is_never_emptied_beyond_the_age_that_was_cleared() {
    let (server, engine) = start_connected("1.57");
    let cleared = clear_cache(
        &engine,
        CacheLimit::UnusedSince {
            moment: UNIX_EPOCH,
            shown_age: Duration::from_secs(60),
        },
    );
    let shorter = CacheAge::SecondsOrMore(NonZeroU64::new(59).unwrap());
    for age in [CacheAge::EveryAge, shorter] {
        assert_not_cleared(engine.prune_cache(&cleared, age));
    }
    assert!(server.list_changes().is_empty());
}
