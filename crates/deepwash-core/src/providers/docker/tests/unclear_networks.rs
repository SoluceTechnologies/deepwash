use serde_json::{Value, json};

use super::fake_engine::Reply;
use super::fixtures::read_snapshot;
use super::in_use::{describe_container, read_with_listed, start_engine};
use super::podman_in_use::{read_podman, start_podman};
use crate::providers::docker::{InUse, Snapshot};

const SHORT_IDENTIFIER: &str = "0123456789ab";

fn list_networks() -> Value {
    json!([
        { "Id": "0123456789abcdef", "Name": "shop" },
        { "Id": "fedcba9876543210", "Name": "other" }
    ])
}

fn read_with_networks(networks: Value, container: &Value) -> Snapshot {
    let server = start_engine();
    server.answer("/networks", networks);
    server.answer("/containers/json", json!([container]));
    server.reply("/containers/one/json", Reply::Json(500, json!({})));
    read_snapshot(&server).unwrap()
}

fn list_uses(snapshot: &Snapshot) -> Vec<InUse> {
    let networks = snapshot.networks.iter();
    networks.map(|network| network.in_use).collect()
}

#[test]
fn a_network_named_by_a_short_identifier_is_in_use() {
    for changes in [
        json!({
            "HostConfig": { "NetworkMode": SHORT_IDENTIFIER },
            "NetworkSettings": { "Networks": { SHORT_IDENTIFIER: { "NetworkID": "" } } }
        }),
        json!({ "HostConfig": { "NetworkMode": SHORT_IDENTIFIER } }),
        json!({ "NetworkSettings": { "Networks": { SHORT_IDENTIFIER: {} } } }),
    ] {
        let snapshot = read_with_networks(list_networks(), &describe_container(&changes));
        assert_eq!(list_uses(&snapshot), [InUse::Yes, InUse::No], "{changes}");
        let named = &snapshot.containers[0].networks.known;
        assert!(named.contains(&"0123456789abcdef".into()), "{named:?}");
    }
}

#[test]
fn a_network_that_is_not_listed_makes_the_unused_ones_uncertain() {
    let networks = json!({ "shop": {}, "gone": { "NetworkID": "aaaa" } });
    let changes = json!({ "NetworkSettings": { "Networks": networks } });
    let snapshot = read_with_networks(list_networks(), &describe_container(&changes));
    assert_eq!(list_uses(&snapshot), [InUse::Yes, InUse::Unknown]);
    let is_named = |note: &String| note.contains("networks") && note.ends_with(": 1");
    assert!(snapshot.notes.iter().any(is_named), "{:?}", snapshot.notes);
}

#[test]
fn a_mode_that_is_no_network_does_not_settle_a_doubt() {
    for (network, mode) in [("gone", "host"), ("gone", "bridge")] {
        let changes = json!({
            "HostConfig": { "NetworkMode": mode },
            "NetworkSettings": { "Networks": { network: {} } }
        });
        let snapshot = read_with_networks(list_networks(), &describe_container(&changes));
        assert_eq!(list_uses(&snapshot), [InUse::Unknown; 2], "{mode}");
    }
}

#[test]
fn one_of_the_two_names_of_a_network_is_enough() {
    let networks = json!({ "shop": { "NetworkID": "made-again-since" } });
    let changes = json!({ "NetworkSettings": { "Networks": networks } });
    let snapshot = read_with_networks(list_networks(), &describe_container(&changes));
    assert_eq!(list_uses(&snapshot), [InUse::Yes, InUse::No]);
}

#[test]
fn a_network_mode_that_is_no_network_leaves_no_doubt() {
    for mode in ["default", "bridge", "host", "none", "container:two"] {
        let changes = json!({ "HostConfig": { "NetworkMode": mode } });
        let snapshot = read_with_networks(list_networks(), &describe_container(&changes));
        assert_eq!(list_uses(&snapshot), [InUse::No; 2], "{mode}");
    }
}

#[test]
fn the_modes_of_podman_are_no_networks_on_podman_only() {
    for mode in ["private", "slirp4netns", "pasta", "pasta:-t,80", "ns:/a"] {
        let container = describe_container(&json!({ "HostConfig": { "NetworkMode": mode } }));
        let server = start_podman();
        server.answer("/containers/json", json!([container]));
        server.reply("/containers/one/json", Reply::Json(500, json!({})));
        assert_eq!(list_uses(&read_podman(&server)), [InUse::No], "{mode}");
        let on_docker = read_with_listed(&container);
        assert_eq!(list_uses(&on_docker), [InUse::Unknown], "{mode}");
    }
}

#[test]
fn a_network_that_only_holds_settings_is_uncertain_when_nobody_names_it() {
    let networks = json!([
        { "Id": "aaaa1111", "Name": "settings", "ConfigOnly": true },
        { "Id": "bbbb2222", "Name": "other-settings", "ConfigOnly": true },
        { "Id": "cccc3333", "Name": "child", "ConfigFrom": { "Network": "bbbb" } }
    ]);
    let snapshot = read_with_networks(networks, &describe_container(&json!({})));
    assert_eq!(
        list_uses(&snapshot),
        [InUse::Unknown, InUse::Yes, InUse::No]
    );
}
