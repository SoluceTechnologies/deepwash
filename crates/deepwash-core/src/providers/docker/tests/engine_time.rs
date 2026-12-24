use serde_json::json;

use super::fake_engine::{FakeEngine, Reply};
use super::fixtures::{at_second, read_snapshot};
use super::podman::start_podman;

#[test]
fn the_time_of_the_engine_is_read_with_its_offset() {
    for server in [FakeEngine::start("1.57"), start_podman()] {
        server.tell_time("2024-03-01T11:20:30.5+01:00");
        let snapshot = read_snapshot(&server).unwrap();
        let expected = at_second(1_709_288_430) + std::time::Duration::from_millis(500);
        assert_eq!(snapshot.engine_time, Some(expected));
        assert!(!snapshot.notes.iter().any(|note| note.contains("time")));
    }
}

#[test]
fn a_time_that_is_missing_is_unknown_and_said() {
    for reply in [
        Reply::Json(200, json!({ "ID": "one" })),
        Reply::Json(200, json!({ "SystemTime": "" })),
        Reply::Json(200, json!({ "SystemTime": "now" })),
        Reply::Json(500, json!({ "message": "busy" })),
        Reply::HangsUp,
    ] {
        let server = FakeEngine::start("1.57");
        server.reply("/info", reply.clone());
        let snapshot = read_snapshot(&server).unwrap();
        assert_eq!(snapshot.engine_time, None, "{reply:?}");
        assert_eq!(snapshot.notes.len(), 1, "{reply:?}");
        assert!(snapshot.notes[0].contains("does not say its time"));
    }
}
