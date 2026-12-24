use std::thread;
use std::time::{Duration, Instant};

use serde_json::json;

use super::fake_engine::{FakeEngine, Reply};
use super::fixtures::{SHORT, allow_long_answers, connect, find_endpoint, refuse_program};
use crate::exec::EngineError;
use crate::model::{CancelToken, Size};
use crate::providers::docker::engine::{Engine, TimeLimits};
use crate::providers::docker::{ContainerState, Snapshot, UsedNames};

const FAR_BELOW_THE_LIMIT: Duration = Duration::from_secs(10);

fn read_within(
    server: &FakeEngine,
    limits: TimeLimits,
    cancel: &CancelToken,
) -> Result<Snapshot, EngineError> {
    let mut engine = Engine::connect_within(&find_endpoint(&server.host), limits, cancel)?;
    engine.ask_program = refuse_program;
    engine.snapshot(cancel)
}

#[test]
fn an_engine_that_never_answers_is_given_up() {
    for reply in [Reply::Never, Reply::StopsAfterHeaders] {
        let server = FakeEngine::start("1.57");
        server.reply("/version", reply.clone());
        let limits = TimeLimits {
            opening: SHORT,
            ..allow_long_answers()
        };
        let error = read_within(&server, limits, &CancelToken::new()).unwrap_err();
        assert_eq!(error, EngineError::TooSlow { limit: SHORT }, "{reply:?}");
        server.answer("/version", json!({ "ApiVersion": "1.57" }));
        server.reply("/volumes", reply.clone());
        let limits = TimeLimits {
            listing: SHORT,
            ..allow_long_answers()
        };
        let error = read_within(&server, limits, &CancelToken::new()).unwrap_err();
        assert_eq!(error, EngineError::TooSlow { limit: SHORT }, "{reply:?}");
    }
}

#[test]
fn cancelling_stops_every_question_at_once() {
    for path in [
        "/version",
        "/info",
        "/images/json",
        "/images/json?all",
        "/system/df",
        "/containers/json",
        "/containers/one/json",
    ] {
        let server = FakeEngine::start("1.57");
        let container = json!({ "Id": "one", "ImageID": "sha256:hidden", "State": "exited" });
        server.answer("/containers/json", json!([container]));
        server.reply(path, Reply::StopsAfterHeaders);
        let cancel = CancelToken::new();
        let started = Instant::now();
        let error = thread::scope(|scope| {
            scope.spawn(|| {
                thread::sleep(SHORT);
                cancel.cancel();
            });
            read_within(&server, allow_long_answers(), &cancel).unwrap_err()
        });
        assert_eq!(error, EngineError::Cancelled, "{path}");
        assert!(started.elapsed() < FAR_BELOW_THE_LIMIT, "{path}");
    }
}

#[test]
fn a_slow_disk_usage_leaves_sizes_unknown() {
    let server = FakeEngine::start("1.57");
    server.reply("/system/df", Reply::Never);
    let limits = TimeLimits {
        disk_usage: SHORT,
        ..allow_long_answers()
    };
    let snapshot = read_within(&server, limits, &CancelToken::new()).unwrap();
    assert_eq!(snapshot.cache, None);
    assert_eq!(snapshot.notes.len(), 1);
}

#[test]
fn slow_inspections_share_one_limit_and_keep_what_is_known() {
    let server = FakeEngine::start("1.57");
    let containers: Vec<_> = (0..50)
        .map(|number| json!({ "Id": format!("c{number}"), "State": "exited" }))
        .collect();
    server.answer("/containers/json", json!(containers));
    for number in 0..50 {
        server.reply(&format!("/containers/c{number}/json"), Reply::Never);
    }
    let limits = TimeLimits {
        inspections: SHORT,
        ..allow_long_answers()
    };
    let started = Instant::now();
    let snapshot = read_within(&server, limits, &CancelToken::new()).unwrap();
    assert!(started.elapsed() < FAR_BELOW_THE_LIMIT);
    assert_eq!(snapshot.containers.len(), 50);
    for container in &snapshot.containers {
        assert_eq!(container.state, ContainerState::Exited);
        assert_eq!(container.finished_at, None);
        assert_eq!(container.writable_bytes, Size::Unknown);
    }
    let container = &snapshot.containers[0];
    assert_eq!(container.volumes, UsedNames::nothing_known());
    assert_eq!(container.mounted_images, UsedNames::nothing_known());
    assert_eq!(container.networks, UsedNames::nothing_known());
    for expected in ["size", "volumes", "networks", "images"] {
        let is_named = |note: &String| note.contains(expected) && note.ends_with(": 50");
        assert!(snapshot.notes.iter().any(is_named), "{expected}");
    }
}

#[test]
fn a_container_found_later_has_no_limit_of_its_own() {
    let server = FakeEngine::start("1.57");
    let slow = json!({ "Id": "slow", "State": "exited" });
    let new = json!({ "Id": "new", "State": "exited" });
    server.answer_once("/containers/json", json!([slow]));
    server.answer("/containers/json", json!([slow, new]));
    server.reply("/containers/slow/json", Reply::Never);
    let inspected = json!({ "Id": "new", "State": { "Status": "exited" }, "SizeRw": 5 });
    server.answer("/containers/new/json", inspected);
    let limits = TimeLimits {
        inspections: SHORT,
        ..allow_long_answers()
    };
    let snapshot = read_within(&server, limits, &CancelToken::new()).unwrap();
    let new = snapshot.containers.iter().find(|one| one.id == "new");
    assert_eq!(new.unwrap().writable_bytes, Size::Unknown);
}

#[test]
fn an_engine_can_be_dropped_inside_another_runtime() {
    let server = FakeEngine::start("1.57");
    let engine = connect(&server).unwrap();
    let other = tokio::runtime::Builder::new_current_thread()
        .build()
        .unwrap();
    other.block_on(async move { drop(engine) });
}
