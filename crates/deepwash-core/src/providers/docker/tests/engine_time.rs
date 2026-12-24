use std::time::{Duration, Instant};

use serde_json::json;

use super::fake_engine::{FakeEngine, Reply};
use super::fixtures::{at_second, connect, read_snapshot};
use super::podman::start_podman;
use crate::exec::EngineError;
use crate::model::CancelToken;

const LONGEST_WAIT: Duration = Duration::from_secs(10);

#[test]
fn the_time_of_the_engine_is_read_with_its_offset() {
    for server in [FakeEngine::start("1.57"), start_podman()] {
        server.tell_time("2024-03-01T11:20:30.5+01:00");
        let snapshot = read_snapshot(&server).unwrap();
        let expected = at_second(1_709_288_430) + Duration::from_millis(500);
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

fn count_questions(server: &FakeEngine) -> usize {
    let requests = server.list_requests().into_iter();
    requests.filter(|path| path.ends_with("/info")).count()
}

#[test]
fn cancelling_the_question_about_the_time_cancels_the_snapshot() {
    let server = FakeEngine::start("1.57");
    let engine = connect(&server).unwrap();
    server.reply("/info", Reply::Never);
    let cancel = CancelToken::new();
    let answer = std::thread::scope(|scope| {
        scope.spawn(|| {
            let deadline = Instant::now() + LONGEST_WAIT;
            while count_questions(&server) < 2 && Instant::now() < deadline {
                std::thread::yield_now();
            }
            cancel.cancel();
        });
        engine.snapshot(&cancel)
    });
    assert_eq!(answer, Err(EngineError::Cancelled));
    assert_eq!(count_questions(&server), 2);
}
