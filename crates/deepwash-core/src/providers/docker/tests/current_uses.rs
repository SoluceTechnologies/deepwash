use serde_json::{Value, json};

use super::fake_engine::{FakeEngine, Reply};
use super::fixtures::connect;
use super::in_use::{describe_container, start_engine};
use crate::exec::{CurrentUses, EngineError};
use crate::model::{CancelToken, DockerKind, InUse};

fn read_uses(server: &FakeEngine) -> Result<CurrentUses, EngineError> {
    connect(server)?.read_current_uses(&CancelToken::new())
}

fn find_use(uses: &CurrentUses, kind: DockerKind, id: &str) -> Option<InUse> {
    uses.get(&(kind, id.to_string())).copied()
}

fn add_stopped_container(server: &FakeEngine, inspected: &Value) {
    let listed = describe_container(&json!({}));
    server.answer("/containers/json", json!([listed]));
    server.answer("/containers/one/json", inspected.clone());
}

fn inspect_with(mounts: &Value, networks: &Value) -> Value {
    json!({
        "Id": "one", "Name": "/one", "Image": "sha256:app",
        "State": { "Status": "exited" },
        "Mounts": mounts,
        "NetworkSettings": { "Networks": networks }
    })
}

#[test]
fn without_a_container_every_object_is_listed_and_free() {
    let uses = read_uses(&start_engine()).unwrap();
    for (kind, id) in [
        (DockerKind::Image, "sha256:app"),
        (DockerKind::Image, "sha256:old"),
        (DockerKind::Volume, "data"),
        (DockerKind::Network, "net1"),
    ] {
        assert_eq!(find_use(&uses, kind, id), Some(InUse::No), "{id}");
    }
    assert_eq!(find_use(&uses, DockerKind::Image, "sha256:new"), None);
    assert_eq!(uses.len(), 4);
}

#[test]
fn a_stopped_container_that_only_an_inspection_describes_counts() {
    let server = start_engine();
    let mounts = json!([{ "Type": "volume", "Name": "data" }]);
    let networks = json!({ "shop": { "NetworkID": "net1" } });
    add_stopped_container(&server, &inspect_with(&mounts, &networks));
    let uses = read_uses(&server).unwrap();
    for (kind, id, expected) in [
        (DockerKind::Image, "sha256:app", InUse::Yes),
        (DockerKind::Image, "sha256:old", InUse::No),
        (DockerKind::Volume, "data", InUse::Yes),
        (DockerKind::Network, "net1", InUse::Yes),
    ] {
        assert_eq!(find_use(&uses, kind, id), Some(expected), "{id}");
    }
}

#[test]
fn a_new_container_that_mounts_an_image_keeps_it() {
    let server = start_engine();
    let mounts = json!([{ "Type": "image", "Name": "tools:1", "Source": "/made/up" }]);
    add_stopped_container(&server, &inspect_with(&mounts, &json!({})));
    let uses = read_uses(&server).unwrap();
    let found = find_use(&uses, DockerKind::Image, "sha256:old");
    assert_eq!(found, Some(InUse::Unknown));
}

#[test]
fn a_container_that_cannot_be_inspected_leaves_a_doubt() {
    let server = start_engine();
    let listed = json!({ "Id": "one", "State": "exited" });
    server.answer("/containers/json", json!([listed]));
    server.reply("/containers/one/json", Reply::Json(500, json!({})));
    let uses = read_uses(&server).unwrap();
    assert!(uses.values().all(|in_use| *in_use == InUse::Unknown));
}

#[test]
fn neither_a_size_nor_the_disk_usage_is_computed() {
    let server = start_engine();
    add_stopped_container(&server, &inspect_with(&json!([]), &json!({})));
    read_uses(&server).unwrap();
    let requests = server.list_requests();
    let inspections = requests
        .iter()
        .filter(|request| request.contains("/containers/one/json"));
    assert_eq!(inspections.count(), 1);
    for costly in ["/system/df", "?size=true"] {
        let is_asked = requests.iter().any(|request| request.contains(costly));
        assert!(!is_asked, "{costly}: {requests:?}");
    }
}

#[test]
fn a_list_that_fails_and_a_cancelled_question_give_no_uses() {
    let server = start_engine();
    let engine = connect(&server).unwrap();
    let cancel = CancelToken::new();
    cancel.cancel();
    let cancelled = engine.read_current_uses(&cancel);
    assert_eq!(cancelled, Err(EngineError::Cancelled));
    server.reply(
        "/containers/json",
        Reply::Json(500, json!({ "message": "busy" })),
    );
    assert!(read_uses(&server).is_err());
}
