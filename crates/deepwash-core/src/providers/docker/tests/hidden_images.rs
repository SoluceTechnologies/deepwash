use std::thread;

use serde_json::{Value, json};

use super::fake_engine::{FakeEngine, Reply};
use super::fixtures::{SHORT, allow_long_answers, connect, find_endpoint, read_snapshot};
use super::images::describe_image;
use super::in_use::{IDENTIFIER, describe_container, list_image_uses, start_engine};
use super::podman_in_use::{read_podman, start_podman};
use crate::exec::EngineError;
use crate::model::CancelToken;
use crate::providers::docker::engine::{Engine, TimeLimits};
use crate::providers::docker::{InUse, Snapshot};

const COMPLETE_LIST: &str = "/images/json?all";

fn hide_an_image(server: &FakeEngine, hidden: &str) {
    let images = ["sha256:app", "sha256:old", hidden].map(|id| describe_image(id, &[], 1, 0));
    server.answer(COMPLETE_LIST, json!(images));
}

fn run_container(server: &FakeEngine, changes: &Value) {
    server.answer("/containers/json", json!([describe_container(changes)]));
    server.reply("/containers/one/json", Reply::Json(500, json!({})));
}

fn list_notes_about<'text>(snapshot: &'text Snapshot, words: &str) -> Vec<&'text String> {
    let notes = snapshot.notes.iter();
    notes.filter(|note| note.contains(words)).collect()
}

fn read_with_the_complete_list(reply: Reply, image_of_the_container: &str) -> Snapshot {
    let server = start_engine();
    server.reply(COMPLETE_LIST, reply);
    run_container(&server, &json!({ "ImageID": image_of_the_container }));
    let limits = TimeLimits {
        listing: SHORT,
        ..allow_long_answers()
    };
    let cancel = CancelToken::new();
    let endpoint = find_endpoint(&server.host);
    let engine = Engine::connect_within(&endpoint, limits, &cancel).unwrap();
    engine.snapshot(&cancel).unwrap()
}

#[test]
fn a_container_of_an_image_that_the_usual_list_leaves_out_makes_no_doubt() {
    let hidden = format!("sha256:{IDENTIFIER}");
    let mount = json!({ "Type": "image", "Name": hidden });
    for changes in [
        json!({ "ImageID": hidden }),
        json!({ "ImageID": IDENTIFIER }),
        json!({ "ImageID": "sha256:app", "Mounts": [mount] }),
    ] {
        let server = start_engine();
        hide_an_image(&server, &hidden);
        run_container(&server, &changes);
        let snapshot = read_snapshot(&server).unwrap();
        assert_eq!(snapshot.images.len(), 2, "{changes}");
        assert_eq!(snapshot.images[1].in_use, InUse::No, "{changes}");
        assert!(list_notes_about(&snapshot, "image").is_empty(), "{changes}");
    }
}

#[test]
fn podman_is_asked_for_its_hidden_images_too() {
    let server = start_podman();
    hide_an_image(&server, IDENTIFIER);
    run_container(
        &server,
        &json!({ "ImageID": format!("sha256:{IDENTIFIER}") }),
    );
    let snapshot = read_podman(&server);
    assert_eq!(list_image_uses(&snapshot), [InUse::No; 2]);
}

#[test]
fn the_complete_list_is_asked_after_the_containers() {
    let server = start_engine();
    run_container(&server, &json!({ "ImageID": "sha256:hidden" }));
    read_snapshot(&server).unwrap();
    let requests = server.list_requests();
    let find_last = |words: &str| requests.iter().rposition(|target| target.contains(words));
    let complete = find_last("all=true").filter(|index| requests[*index].contains("/images/"));
    assert!(complete.is_some(), "{requests:?}");
    assert!(complete > find_last("/containers/"), "{requests:?}");
}

#[test]
fn the_complete_list_is_asked_only_when_a_container_needs_it() {
    let mount = |name: &str| json!([{ "Type": "image", "Name": name }]);
    for (changes, is_needed) in [
        (json!({}), false),
        (json!({ "Mounts": mount("sha256:old") }), false),
        (json!({ "ImageID": "sha256:hidden" }), true),
        (json!({ "Mounts": mount(IDENTIFIER) }), true),
    ] {
        let server = start_engine();
        run_container(&server, &changes);
        read_snapshot(&server).unwrap();
        let requests = server.list_requests();
        let is_complete_list =
            |target: &String| target.contains("/images/") && target.contains("all=true");
        assert_eq!(
            requests.iter().any(is_complete_list),
            is_needed,
            "{changes}"
        );
    }
    let server = start_engine();
    server.reply(COMPLETE_LIST, Reply::HangsUp);
    assert_eq!(read_snapshot(&server).unwrap().notes, [""; 0]);
}

#[test]
fn shared_sizes_are_asked_with_the_usual_list_only() {
    let server = start_engine();
    read_snapshot(&server).unwrap();
    let mut requests = server.list_requests();
    requests.retain(|target| target.contains("shared-size=true"));
    assert_eq!(requests.len(), 1, "{requests:?}");
    assert!(requests[0].contains("all=false"), "{requests:?}");
    assert!(!requests[0].contains("dangling"), "{requests:?}");
}

#[test]
fn a_cancel_during_the_complete_list_stops_the_scan() {
    let server = start_engine();
    run_container(&server, &json!({ "ImageID": "sha256:hidden" }));
    server.reply(COMPLETE_LIST, Reply::Never);
    let engine = connect(&server).unwrap();
    let cancel = CancelToken::new();
    let error = thread::scope(|scope| {
        scope.spawn(|| {
            thread::sleep(SHORT);
            cancel.cancel();
        });
        engine.snapshot(&cancel).unwrap_err()
    });
    assert_eq!(error, EngineError::Cancelled);
}

#[test]
fn an_image_missing_from_the_complete_list_is_a_doubt_that_says_the_truth() {
    let mount = json!({ "Type": "image", "Name": IDENTIFIER });
    for changes in [
        json!({ "ImageID": "sha256:gone" }),
        json!({ "ImageID": "sha256:app", "Mounts": [mount] }),
    ] {
        let server = start_engine();
        run_container(&server, &changes);
        let snapshot = read_snapshot(&server).unwrap();
        assert_eq!(snapshot.images[1].in_use, InUse::Unknown, "{changes}");
        let notes = list_notes_about(&snapshot, "images that the engine does not list");
        assert_eq!(notes.len(), 1, "{:?}", snapshot.notes);
        assert!(notes[0].ends_with(": 1"), "{notes:?}");
        assert!(list_notes_about(&snapshot, "do not say clearly").is_empty());
    }
}

#[test]
fn an_image_mounted_by_name_is_not_called_missing() {
    let server = start_engine();
    let mount = json!({ "Type": "image", "Name": "tools:1" });
    run_container(&server, &json!({ "Mounts": [mount] }));
    let snapshot = read_snapshot(&server).unwrap();
    assert_eq!(list_image_uses(&snapshot), [InUse::Yes, InUse::Unknown]);
    assert_eq!(list_notes_about(&snapshot, "do not say clearly").len(), 1);
    assert!(list_notes_about(&snapshot, "does not list").is_empty());
}

#[test]
fn without_the_complete_list_only_what_is_not_found_is_uncertain() {
    for reply in [
        Reply::Json(500, json!({ "message": "broken" })),
        Reply::CutInTheMiddle,
        Reply::Never,
    ] {
        let snapshot = read_with_the_complete_list(reply.clone(), "sha256:hidden");
        assert_eq!(list_image_uses(&snapshot), [InUse::Unknown; 2]);
        let notes = list_notes_about(&snapshot, "complete list of images");
        assert_eq!(notes.len(), 1, "{reply:?} {:?}", snapshot.notes);
        let snapshot = read_with_the_complete_list(reply, "sha256:app");
        assert_eq!(list_image_uses(&snapshot), [InUse::Yes, InUse::No]);
    }
}
