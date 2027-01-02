use serde_json::{Value, json};

use super::connected_fixtures::{Connected, RESTARTED};
use crate::exec::engine::tests::fixtures::refuse_with;
use crate::model::Size;

fn assert_stays(connected: &Connected, object: &str, expected_reason: &str) {
    let applied = connected.remove(&[object]);
    let reason = applied.explain_skip(&connected.identify(object));
    assert!(reason.contains(expected_reason), "{reason}");
    assert!(connected.list_changes().is_empty());
}

fn scan_with(volumes_of_new_container: &Value, networks_of_new_container: &Value) -> Connected {
    let mut connected = Connected::new();
    connected.scan(false);
    connected.add_container(
        "new",
        "exited",
        volumes_of_new_container,
        networks_of_new_container,
    );
    connected
}

#[test]
fn a_container_that_was_restarted_stays() {
    let mut connected = Connected::new();
    connected.scan(false);
    connected.change_container("web", &json!({ "Status": "running", "Running": true }));
    assert_stays(&connected, "container:web", "is running");
}

#[test]
fn a_container_that_ran_again_and_stopped_stays() {
    let mut connected = Connected::new();
    connected.scan(false);
    let state = json!({
        "Status": "exited", "StartedAt": RESTARTED, "FinishedAt": RESTARTED
    });
    connected.change_container("web", &state);
    assert_stays(&connected, "container:web", "ran again");
}

#[test]
fn a_container_replaced_under_the_same_name_stays() {
    let mut connected = Connected::new();
    connected.scan(false);
    let route = "/containers/web/json";
    connected.server.reply(route, refuse_with(404));
    connected.add_container("other", "exited", &json!([]), &json!({}));
    assert_stays(&connected, "container:web", "no longer exists");
}

#[test]
fn a_running_container_goes_with_force_only_when_it_was_shown_running_with_all() {
    let mut connected = Connected::new();
    connected.add_container("busy", "running", &json!([]), &json!({}));
    connected.scan(true);
    connected.change_container("web", &json!({ "Status": "running", "Running": true }));
    let applied = connected.remove(&["container:web", "container:busy"]);
    applied.explain_skip(&connected.identify("container:web"));
    assert_eq!(
        connected.server.list_changes(),
        ["DELETE /v1.57/containers/busy?v=false&force=true&link=false"]
    );
    assert_eq!(applied.report.freed, Size::Estimated(100));
}

#[test]
fn an_image_that_got_a_name_stays() {
    let mut connected = Connected::new();
    connected.scan(false);
    connected.list_images(&[("sha256:app", &[]), ("sha256:old", &["precious:1"])]);
    assert_stays(&connected, "image:sha256:old", "no longer what the scan");
}

#[test]
fn an_image_that_was_pulled_again_by_its_digest_stays() {
    let mut connected = Connected::new();
    connected.scan(false);
    let pulled = json!({
        "Id": "sha256:old", "RepoTags": [], "RepoDigests": ["registry.example/precious@sha256:1"]
    });
    let route = "/images/sha256:old/json";
    connected.server.answer(route, pulled);
    assert_stays(
        &connected,
        "image:sha256:old",
        "which the scan did not find",
    );
}

#[test]
fn an_image_that_a_new_container_mounts_stays() {
    let mounts = json!([{ "Type": "image", "Name": "tools:1", "Source": "/made/up" }]);
    let connected = scan_with(&mounts, &json!({}));
    assert_stays(&connected, "image:sha256:old", "no longer certain");
}

#[test]
fn a_volume_that_a_new_stopped_container_uses_stays() {
    let mounts = json!([{ "Type": "volume", "Name": "data" }]);
    let connected = scan_with(&mounts, &json!({}));
    assert_stays(&connected, "volume:data", "something uses");
}

#[test]
fn a_network_that_a_new_stopped_container_uses_stays() {
    for networks in [
        json!({ "shop": {} }),
        json!({ "a": { "NetworkID": "shop" } }),
    ] {
        let connected = scan_with(&json!([]), &networks);
        assert_stays(&connected, "network:shop", "something uses");
    }
}

#[test]
fn a_volume_created_again_under_the_same_name_stays() {
    let mut connected = Connected::new();
    connected.scan(false);
    connected.list_volumes(&[("data", RESTARTED)]);
    assert_stays(&connected, "volume:data", "no longer what the scan");
}
