use serde_json::json;

use super::containers::{EXIT_DATE, describe_inspected, describe_listed};
use super::fake_engine::{FakeEngine, Reply};
use super::fixtures::read_snapshot;
use super::in_use::start_engine;
use crate::model::Size;

#[test]
fn a_container_that_vanishes_before_its_inspection_is_left_out() {
    let server = start_engine();
    let (gone, kept) = (
        describe_listed("gone", "exited"),
        describe_listed("one", "exited"),
    );
    server.answer_once("/containers/json", json!([gone, kept]));
    server.answer("/containers/json", json!([kept]));
    let inspected = describe_inspected("exited", EXIT_DATE, Some(1));
    server.answer("/containers/one/json", inspected);
    let snapshot = read_snapshot(&server).unwrap();
    assert_eq!(snapshot.containers.len(), 1);
    assert_eq!(snapshot.containers[0].id, "one");
    assert!(snapshot.notes.is_empty(), "{:?}", snapshot.notes);
}

#[test]
fn a_container_that_is_still_listed_is_kept_when_its_inspection_finds_nothing() {
    for version in ["1.41", "1.57"] {
        let server = FakeEngine::start(version);
        server.answer(
            "/containers/json",
            json!([describe_listed("one", "exited")]),
        );
        let snapshot = read_snapshot(&server).unwrap();
        assert_eq!(snapshot.containers.len(), 1);
        assert_eq!(snapshot.containers[0].writable_bytes, Size::Unknown);
        assert!(
            snapshot
                .notes
                .iter()
                .any(|note| note.contains("exit date: 1"))
        );
    }
}

#[test]
fn a_container_whose_writable_layer_is_missing_is_described_without_its_size() {
    for status in [404, 500] {
        let server = start_engine();
        server.answer(
            "/containers/json",
            json!([describe_listed("one", "exited")]),
        );
        let refusal = json!({ "message": "rw layer snapshot not found for container one" });
        server.reply("/containers/one/json?size", Reply::Json(status, refusal));
        let inspected = describe_inspected("exited", EXIT_DATE, None);
        server.answer("/containers/one/json", inspected);
        let snapshot = read_snapshot(&server).unwrap();
        assert_eq!(snapshot.containers.len(), 1);
        let container = &snapshot.containers[0];
        assert_eq!(container.writable_bytes, Size::Unknown);
        assert!(container.finished_at.is_some());
        assert_eq!(snapshot.notes.len(), 1);
        assert!(snapshot.notes[0].contains("exit date: 1"));
    }
}
