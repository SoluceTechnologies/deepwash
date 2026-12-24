use serde_json::json;

use super::containers::{EXIT_DATE, describe_inspected};
use super::fake_engine::Reply;
use super::fixtures::read_snapshot;
use super::in_use::{describe_container, start_engine};
use crate::providers::docker::{ContainerInfo, ContainerState};

fn read_with_states(first: &str, inspected: Option<&str>, second: &str) -> ContainerInfo {
    let server = start_engine();
    let list = |state: &str| json!([describe_container(&json!({ "State": state }))]);
    server.answer_once("/containers/json", list(first));
    server.answer("/containers/json", list(second));
    let inspected = inspected.map(|state| describe_inspected(state, EXIT_DATE, Some(1)));
    let refused = Reply::Json(500, json!({}));
    let reply = inspected.map_or(refused, |answer| Reply::Json(200, answer));
    server.reply("/containers/one/json", reply);
    read_snapshot(&server).unwrap().containers.remove(0)
}

#[test]
fn a_container_that_the_second_list_shows_active_is_active() {
    for (written, expected) in [
        ("running", ContainerState::Running),
        ("paused", ContainerState::Paused),
        ("restarting", ContainerState::Restarting),
        ("removing", ContainerState::Removing),
    ] {
        for inspected in [Some("exited"), Some("created"), Some("dead"), None] {
            let container = read_with_states("exited", inspected, written);
            assert_eq!(container.state, expected, "{inspected:?}");
            assert_eq!(container.finished_at, None, "{inspected:?}");
        }
    }
}

#[test]
fn the_state_that_protects_more_is_kept() {
    for (one, other, expected) in [
        ("running", "exited", ContainerState::Running),
        ("exited", "", ContainerState::Unknown),
        ("running", "", ContainerState::Running),
        ("dead", "", ContainerState::Unknown),
        ("exited", "dead", ContainerState::Dead),
        ("created", "dead", ContainerState::Dead),
        ("exited", "created", ContainerState::Created),
    ] {
        for (inspected, second) in [(one, other), (other, one)] {
            let container = read_with_states("exited", Some(inspected), second);
            assert_eq!(container.state, expected, "{inspected} {second}");
        }
    }
}

#[test]
fn an_exit_date_stays_when_the_container_has_ended() {
    for (inspected, second) in [("exited", "exited"), ("exited", "dead"), ("dead", "dead")] {
        let container = read_with_states("exited", Some(inspected), second);
        assert!(container.finished_at.is_some(), "{inspected} {second}");
    }
}

#[test]
fn a_new_container_that_was_listed_as_running_is_running() {
    let server = start_engine();
    server.answer_once("/containers/json", json!([]));
    let listed = describe_container(&json!({ "State": "running" }));
    server.answer("/containers/json", json!([listed]));
    let inspected = describe_inspected("exited", EXIT_DATE, Some(1));
    server.answer("/containers/one/json", inspected);
    let container = read_snapshot(&server).unwrap().containers.remove(0);
    assert_eq!(container.state, ContainerState::Running);
    assert_eq!(container.finished_at, None);
}
