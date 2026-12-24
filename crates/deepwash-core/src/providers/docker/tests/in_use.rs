use serde_json::{Value, json};

use super::fake_engine::{FakeEngine, Reply};
use super::fixtures::read_snapshot;
use super::images::describe_image;
use crate::providers::docker::{InUse, MountedImage, Snapshot, UsedNames};

pub const IDENTIFIER: &str = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";

pub fn describe_container(changes: &Value) -> Value {
    let mut container = json!({
        "Id": "one",
        "Image": "app:1",
        "ImageID": "sha256:app",
        "State": "exited",
        "Mounts": [],
        "NetworkSettings": { "Networks": {} }
    });
    for (name, value) in changes.as_object().unwrap() {
        container[name] = value.clone();
    }
    container
}

pub fn start_engine() -> FakeEngine {
    let server = FakeEngine::start("1.57");
    fill_engine(&server);
    server
}

pub fn fill_engine(server: &FakeEngine) {
    let images = ["sha256:app", "sha256:old"].map(|id| describe_image(id, &[], 1, 0));
    server.answer("/images/json", json!(images));
    server.answer("/images/json?dangling", json!(images));
    let volume = json!({
        "Name": "data", "Driver": "local", "Mountpoint": "/made/up", "Labels": null,
        "Scope": "local", "Options": null
    });
    server.answer("/volumes", json!({ "Volumes": [volume] }));
    server.answer("/networks", json!([{ "Id": "net1", "Name": "shop" }]));
}

pub fn read_with_listed(container: &Value) -> Snapshot {
    let server = start_engine();
    server.answer("/containers/json", json!([container]));
    server.reply("/containers/one/json", Reply::Json(500, json!({})));
    read_snapshot(&server).unwrap()
}

pub fn list_image_uses(snapshot: &Snapshot) -> Vec<InUse> {
    snapshot.images.iter().map(|image| image.in_use).collect()
}

#[test]
fn an_object_that_no_container_uses_is_not_in_use() {
    let snapshot = read_snapshot(&start_engine()).unwrap();
    assert_eq!(list_image_uses(&snapshot), [InUse::No, InUse::No]);
    assert_eq!(snapshot.volumes[0].in_use, InUse::No);
    assert_eq!(snapshot.networks[0].in_use, InUse::No);
}

#[test]
fn everything_that_a_container_names_is_in_use() {
    for network in [
        json!({ "shop": {} }),
        json!({ "old": { "NetworkID": "net1" } }),
    ] {
        let snapshot = read_with_listed(&describe_container(&json!({
            "Mounts": [{ "Type": "volume", "Name": "data" }],
            "NetworkSettings": { "Networks": network }
        })));
        assert_eq!(list_image_uses(&snapshot), [InUse::Yes, InUse::No]);
        assert_eq!(snapshot.volumes[0].in_use, InUse::Yes);
        assert_eq!(snapshot.networks[0].in_use, InUse::Yes);
    }
}

#[test]
fn the_network_asked_for_a_container_is_in_use() {
    let snapshot = read_with_listed(&describe_container(
        &json!({ "HostConfig": { "NetworkMode": "shop" } }),
    ));
    assert_eq!(snapshot.networks[0].in_use, InUse::Yes);
    for no_network in ["default", "container:two"] {
        let asked = json!({ "HostConfig": { "NetworkMode": no_network } });
        let snapshot = read_with_listed(&describe_container(&asked));
        assert_eq!(snapshot.containers[0].networks, UsedNames::all(Vec::new()));
    }
}

#[test]
fn what_a_container_uses_is_unknown_when_the_engine_does_not_say_it() {
    let unknown = json!({ "Mounts": null, "NetworkSettings": null, "ImageID": "" });
    let snapshot = read_with_listed(&describe_container(&unknown));
    assert_eq!(list_image_uses(&snapshot), [InUse::Unknown; 2]);
    assert_eq!(snapshot.volumes[0].in_use, InUse::Unknown);
    assert_eq!(snapshot.networks[0].in_use, InUse::Unknown);
    for expected in ["volumes", "networks", "images"] {
        let is_named = |note: &String| note.contains(expected) && note.ends_with(": 1");
        assert!(snapshot.notes.iter().any(is_named), "{expected}");
    }
}

#[test]
fn only_a_named_mount_of_a_known_kind_says_what_is_used() {
    let new_kind = json!({ "Type": "new", "Name": "data" });
    let snapshot = read_with_listed(&describe_container(&json!({ "Mounts": [new_kind] })));
    assert_eq!(snapshot.volumes[0].in_use, InUse::Unknown);
    assert_eq!(list_image_uses(&snapshot), [InUse::Yes, InUse::Unknown]);
    let cluster = json!({ "Type": "cluster", "Name": "data" });
    let snapshot = read_with_listed(&describe_container(&json!({ "Mounts": [cluster] })));
    assert_eq!(snapshot.volumes[0].in_use, InUse::Yes);
    let unnamed = json!({ "Type": "volume" });
    let snapshot = read_with_listed(&describe_container(&json!({ "Mounts": [unnamed] })));
    assert_eq!(snapshot.volumes[0].in_use, InUse::Unknown);
}

#[test]
fn a_mounted_image_is_no_volume_and_makes_every_other_image_uncertain() {
    let mount = json!({ "Type": "image", "Name": "tools:1", "Source": "/made/up/layer" });
    let listed = describe_container(&json!({ "Mounts": [mount] }));
    let snapshot = read_with_listed(&listed);
    let container = &snapshot.containers[0];
    assert_eq!(container.volumes, UsedNames::all(Vec::new()));
    assert_eq!(
        container.mounted_images,
        UsedNames::all(vec![MountedImage {
            name: "tools:1".into(),
            id: None
        }])
    );
    assert_eq!(list_image_uses(&snapshot), [InUse::Yes, InUse::Unknown]);
    assert!(snapshot.notes.iter().any(|note| note.contains("images")));
}

#[test]
fn an_image_mounted_by_its_identifier_is_in_use_and_leaves_no_doubt() {
    for name in [IDENTIFIER.to_string(), format!("sha256:{IDENTIFIER}")] {
        let server = start_engine();
        let id = format!("sha256:{IDENTIFIER}");
        let images = [&id, "sha256:old", "sha256:app"].map(|id| describe_image(id, &[], 1, 0));
        server.answer("/images/json", json!(images));
        let mount = json!({ "Type": "image", "Name": name });
        let listed = describe_container(&json!({ "Mounts": [mount] }));
        server.answer("/containers/json", json!([listed]));
        server.reply("/containers/one/json", Reply::Json(500, json!({})));
        let snapshot = read_snapshot(&server).unwrap();
        assert_eq!(
            list_image_uses(&snapshot),
            [InUse::Yes, InUse::No, InUse::Yes]
        );
    }
}

#[test]
fn an_image_mount_that_only_the_inspection_shows_counts() {
    let server = start_engine();
    let listed = describe_container(&json!({}));
    server.answer("/containers/json", json!([listed]));
    let mut inspected = json!({
        "Id": "one", "Name": "/one", "Image": "sha256:app", "Mounts": [],
        "State": { "Status": "exited" }, "NetworkSettings": { "Networks": {} }
    });
    server.answer("/containers/one/json", inspected.clone());
    let snapshot = read_snapshot(&server).unwrap();
    assert_eq!(list_image_uses(&snapshot), [InUse::Yes, InUse::No]);
    let asked = json!({ "Mounts": [{ "Type": "image", "Source": "tools:1", "Target": "/a" }] });
    inspected["HostConfig"] = asked;
    server.answer("/containers/one/json", inspected);
    let snapshot = read_snapshot(&server).unwrap();
    assert_eq!(list_image_uses(&snapshot), [InUse::Yes, InUse::Unknown]);
}

#[test]
fn the_counts_of_the_engine_show_uses_that_no_container_shows() {
    let server = start_engine();
    let mut images = ["sha256:app", "sha256:old"].map(|id| describe_image(id, &[], 1, 0));
    images[1]["Containers"] = json!(1);
    server.answer("/images/json", json!(images));
    let usage = json!({ "Name": "data", "UsageData": { "RefCount": 1, "Size": 1 } });
    server.answer(
        "/system/df",
        json!({ "VolumeUsage": { "TotalCount": 1, "Items": [usage] }, "BuildCacheUsage": {} }),
    );
    let snapshot = read_snapshot(&server).unwrap();
    assert_eq!(list_image_uses(&snapshot), [InUse::No, InUse::Yes]);
    assert_eq!(snapshot.volumes[0].in_use, InUse::Yes);
}

#[test]
fn an_object_that_other_computers_may_use_is_uncertain() {
    let server = start_engine();
    let networks = json!([
        { "Id": "net1", "Name": "shop", "Scope": "swarm" },
        { "Id": "net2", "Name": "settings", "Scope": "local", "ConfigOnly": true },
        { "Id": "net3", "Name": "child", "Scope": "local", "ConfigFrom": { "Network": "settings" } }
    ]);
    server.answer("/networks", networks);
    let mut volumes = ["global", "local"].map(|scope| {
        json!({
            "Name": scope, "Driver": "made-up", "Mountpoint": "", "Labels": null,
            "Scope": scope, "Options": null
        })
    });
    volumes[1]["ClusterVolume"] = json!({ "ID": "made-up" });
    server.answer("/volumes", json!({ "Volumes": volumes }));
    let snapshot = read_snapshot(&server).unwrap();
    let uses = snapshot.networks.iter().map(|network| network.in_use);
    assert!(uses.eq([InUse::Unknown, InUse::Yes, InUse::No]));
    let uses = snapshot.volumes.iter().map(|volume| volume.in_use);
    assert!(uses.eq([InUse::Unknown; 2]));
}
