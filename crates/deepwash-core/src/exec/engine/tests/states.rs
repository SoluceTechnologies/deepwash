use std::time::{Duration, UNIX_EPOCH};

use serde_json::{Value, json};

use super::fixtures::{refuse_with, start_connected};
use crate::exec::EngineOps;
use crate::model::LastRun;
use crate::safety::LiveState;

const STARTED: &str = "1970-01-01T00:00:10Z";
const FINISHED: &str = "1970-01-01T00:00:20.5Z";
const NEVER: &str = "0001-01-01T00:00:00Z";

fn read_state(changes: &Value) -> LiveState {
    let mut state = json!({
        "Status": "exited", "Running": false, "Paused": false, "Restarting": false,
        "StartedAt": STARTED, "FinishedAt": FINISHED
    });
    for (name, value) in changes.as_object().unwrap() {
        state[name] = value.clone();
    }
    read_answer(&json!({ "Id": "one", "State": state }))
}

fn read_answer(answer: &Value) -> LiveState {
    let (server, engine) = start_connected("1.57");
    server.answer("/containers/one/json", answer.clone());
    engine.container_state("one").unwrap()
}

#[test]
fn a_stopped_container_says_when_it_ran() {
    let expected = LiveState::Stopped(LastRun::Ended {
        started: Some(UNIX_EPOCH + Duration::from_secs(10)),
        finished: Some(UNIX_EPOCH + Duration::from_millis(20_500)),
    });
    assert_eq!(read_state(&json!({})), expected);
    assert_eq!(read_state(&json!({ "Status": "dead" })), expected);
}

#[test]
fn a_date_that_is_missing_or_says_never_is_none() {
    for date in [json!(null), json!(NEVER), json!("yesterday")] {
        let expected = LiveState::Stopped(LastRun::Ended {
            started: Some(UNIX_EPOCH + Duration::from_secs(10)),
            finished: None,
        });
        assert_eq!(read_state(&json!({ "FinishedAt": date })), expected);
    }
}

#[test]
fn a_container_that_never_started_says_so() {
    let state = json!({ "Status": "created", "StartedAt": NEVER, "FinishedAt": NEVER });
    assert_eq!(
        read_state(&state),
        LiveState::Stopped(LastRun::NeverStarted)
    );
}

#[test]
fn every_sign_of_a_running_container_counts() {
    for state in [
        json!({ "Status": "running" }),
        json!({ "Status": "paused" }),
        json!({ "Status": "restarting" }),
        json!({ "Running": true }),
        json!({ "Paused": true }),
        json!({ "Restarting": true }),
        json!({ "Status": null, "Running": true }),
    ] {
        assert_eq!(read_state(&state), LiveState::Running, "{state}");
    }
}

#[test]
fn a_state_that_is_not_clear_is_never_taken_for_stopped() {
    for state in [json!({ "Status": null }), json!({ "Status": "" })] {
        assert_eq!(read_state(&state), LiveState::Unclear, "{state}");
    }
    assert_eq!(read_answer(&json!({ "Id": "one" })), LiveState::Unclear);
    let removing = json!({ "Status": "removing" });
    assert_eq!(read_state(&removing), LiveState::BeingRemoved);
}

#[test]
fn an_answer_about_another_container_is_not_clear() {
    for id in [json!("other"), json!(null)] {
        let state = json!({ "Status": "exited", "FinishedAt": FINISHED });
        let answer = json!({ "Id": id, "State": state });
        assert_eq!(read_answer(&answer), LiveState::Unclear, "{id}");
    }
}

#[test]
fn only_a_missing_container_is_gone() {
    let (server, engine) = start_connected("1.57");
    server.reply("/containers/one/json", refuse_with(404));
    assert_eq!(engine.container_state("one"), Ok(LiveState::Gone));
    server.reply("/containers/one/json", refuse_with(500));
    assert!(engine.container_state("one").is_err());
}
