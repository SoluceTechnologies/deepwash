use serde_json::{Value, json};

use super::fake_engine::{FakeEngine, Reply};
use super::fixtures::{at_second, read_snapshot};
use super::in_use::start_engine;
use crate::exec::EngineError;
use crate::model::Size;
use crate::providers::docker::{ContainerInfo, ContainerState, UsedNames};

pub const EXIT_DATE: &str = "2024-03-01T10:20:30.123456789Z";
const EXIT_SECOND: u64 = 1_709_288_430;

pub fn describe_listed(id: &str, state: &str) -> Value {
    json!({
        "Id": id,
        "Names": [format!("/other/{id}"), format!("/{id}-name")],
        "Image": "app:1",
        "ImageID": "sha256:app",
        "State": state,
        "Labels": { "com.docker.compose.project": "shop" },
        "Mounts": [
            { "Type": "volume", "Name": "data", "Destination": "/data" },
            { "Type": "bind", "Source": "/made/up", "Destination": "/src" }
        ],
        "NetworkSettings": { "Networks": { "shop": { "NetworkID": "net1" } } }
    })
}

pub fn describe_inspected(state: &str, finished: &str, size: Option<i64>) -> Value {
    let mut answer = json!({
        "Id": "one",
        "Name": "/one-name",
        "Image": "sha256:app",
        "State": { "Status": state, "FinishedAt": finished },
        "Mounts": [{ "Type": "volume", "Name": "data" }],
        "NetworkSettings": { "Networks": { "shop": { "NetworkID": "net1" } } }
    });
    if let Some(size) = size {
        answer["SizeRw"] = json!(size);
    }
    answer
}

fn read_one(listed: &Value, inspected: Reply) -> (ContainerInfo, Vec<String>) {
    let server = start_engine();
    server.answer("/containers/json", json!([listed]));
    server.reply("/containers/one/json", inspected);
    let mut snapshot = read_snapshot(&server).unwrap();
    (snapshot.containers.remove(0), snapshot.notes)
}

fn read_inspected(state: &str, finished: &str, size: Option<i64>) -> ContainerInfo {
    let inspected = describe_inspected(state, finished, size);
    read_one(
        &describe_listed("one", "exited"),
        Reply::Json(200, inspected),
    )
    .0
}

#[test]
fn a_stopped_container_is_described_completely() {
    let container = read_inspected("exited", EXIT_DATE, Some(4_096));
    assert_eq!(container.id, "one");
    assert_eq!(container.name, "one-name");
    assert_eq!(container.image.as_deref(), Some("app:1"));
    assert_eq!(container.image_id.as_deref(), Some("sha256:app"));
    assert_eq!(container.state, ContainerState::Exited);
    let whole_second = at_second(EXIT_SECOND);
    let after_the_second = container.finished_at.unwrap().duration_since(whole_second);
    assert_eq!(after_the_second.unwrap().as_nanos() / 100, 1_234_567);
    assert_eq!(container.writable_bytes, Size::Exact(4_096));
    assert_eq!(container.volumes, UsedNames::all(vec!["data".into()]));
    assert_eq!(
        container.networks,
        UsedNames::all(vec!["net1".into(), "shop".into()])
    );
    assert_eq!(container.compose_project.as_deref(), Some("shop"));
}

#[test]
fn a_size_that_was_not_computed_is_unknown_and_zero_is_zero() {
    assert_eq!(
        read_inspected("exited", EXIT_DATE, None).writable_bytes,
        Size::Unknown
    );
    assert_eq!(
        read_inspected("exited", EXIT_DATE, Some(-1)).writable_bytes,
        Size::Unknown
    );
    assert_eq!(
        read_inspected("exited", EXIT_DATE, Some(0)).writable_bytes,
        Size::Exact(0)
    );
}

#[test]
fn a_date_that_says_never_or_nothing_is_none() {
    for date in [
        "0001-01-01T00:00:00Z",
        "",
        "yesterday",
        "2024-13-01T00:00:00Z",
    ] {
        let container = read_inspected("exited", date, None);
        assert_eq!(container.finished_at, None, "{date}");
    }
}

#[test]
fn the_last_start_is_read_like_the_exit() {
    for (state, started, expected) in [
        (
            "exited",
            "2024-03-01T10:20:30Z",
            Some(at_second(EXIT_SECOND)),
        ),
        ("exited", "0001-01-01T00:00:00Z", None),
        ("running", "2024-03-01T10:20:30Z", None),
    ] {
        let mut inspected = describe_inspected(state, EXIT_DATE, None);
        inspected["State"]["StartedAt"] = json!(started);
        let listed = describe_listed("one", "exited");
        let (container, _) = read_one(&listed, Reply::Json(200, inspected));
        assert_eq!(container.started_at, expected, "{state} {started}");
    }
}

#[test]
fn a_container_that_restarted_since_the_list_is_running() {
    let container = read_inspected("running", EXIT_DATE, None);
    assert_eq!(container.state, ContainerState::Running);
    assert_eq!(container.finished_at, None);
}

#[test]
fn every_state_is_recognised_and_a_missing_one_is_unknown() {
    for (written, expected) in [
        ("created", ContainerState::Created),
        ("running", ContainerState::Running),
        ("stopping", ContainerState::Running),
        ("paused", ContainerState::Paused),
        ("restarting", ContainerState::Restarting),
        ("removing", ContainerState::Removing),
        ("exited", ContainerState::Exited),
        ("stopped", ContainerState::Exited),
        ("dead", ContainerState::Dead),
        ("", ContainerState::Unknown),
    ] {
        assert_eq!(
            read_inspected(written, "", None).state,
            expected,
            "{written}"
        );
    }
}

#[test]
fn a_container_that_cannot_be_inspected_stays_with_what_is_known() {
    for reply in [
        Reply::Json(500, json!({ "message": "broken" })),
        Reply::Text("not json".into()),
        Reply::CutInTheMiddle,
    ] {
        let (container, notes) = read_one(&describe_listed("one", "exited"), reply.clone());
        assert_eq!(container.state, ContainerState::Exited);
        assert_eq!(container.image_id.as_deref(), Some("sha256:app"));
        assert_eq!(container.volumes, UsedNames::all(vec!["data".into()]));
        assert_eq!(
            container.networks,
            UsedNames::all(vec!["net1".into(), "shop".into()])
        );
        assert_eq!(container.finished_at, None);
        assert_eq!(container.writable_bytes, Size::Unknown);
        assert_eq!(notes.len(), 1, "{reply:?}");
        assert!(notes[0].contains("exit date: 1"), "{notes:?}");
    }
}

#[test]
fn a_missing_image_identifier_is_none() {
    let mut listed = describe_listed("one", "exited");
    listed["ImageID"] = json!("");
    let mut inspected = describe_inspected("exited", EXIT_DATE, None);
    inspected["Image"] = json!("");
    let (container, _) = read_one(&listed, Reply::Json(200, inspected));
    assert_eq!(container.image_id, None);
}

#[test]
fn at_most_eight_containers_are_inspected_at_once() {
    let server = FakeEngine::start("1.57");
    let names: Vec<String> = (0..40).map(|number| format!("c{number}")).collect();
    let listed: Vec<Value> = names
        .iter()
        .map(|name| describe_listed(name, "exited"))
        .collect();
    server.answer("/containers/json", json!(listed));
    for name in &names {
        let inspected = describe_inspected("exited", EXIT_DATE, Some(1));
        server.answer(&format!("/containers/{name}/json"), inspected);
    }
    let snapshot = read_snapshot(&server).unwrap();
    let found: Vec<&str> = snapshot
        .containers
        .iter()
        .map(|container| container.id.as_str())
        .collect();
    assert_eq!(found, names);
    let most = server.count_most_inspections();
    assert!((2..=8).contains(&most), "{most} at once");
}

#[test]
fn a_name_with_terminal_escapes_is_kept_exactly() {
    let name = "one\u{1b}[31m\u{202e}";
    let mut inspected = describe_inspected("exited", EXIT_DATE, None);
    inspected["Name"] = json!(format!("/{name}"));
    let (container, _) = read_one(
        &describe_listed("one", "exited"),
        Reply::Json(200, inspected),
    );
    assert_eq!(container.name, name);
}

#[test]
fn a_container_without_identifier_refuses_the_whole_answer() {
    let server = FakeEngine::start("1.57");
    server.answer(
        "/containers/json",
        json!([{ "Names": ["/a"], "State": "exited" }]),
    );
    let error = read_snapshot(&server).unwrap_err();
    assert!(
        matches!(error, EngineError::UnexpectedAnswer { .. }),
        "{error}"
    );
}
