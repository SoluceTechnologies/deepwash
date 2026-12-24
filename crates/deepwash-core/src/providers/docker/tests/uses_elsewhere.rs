use serde_json::{Value, json};

use super::fake_engine::{FakeEngine, Reply};
use super::fixtures::read_snapshot;
use super::images::describe_image;
use super::in_use::{describe_container, start_engine};
use crate::providers::docker::{InUse, Snapshot};

fn read_with_a_user(server: &FakeEngine, changes: &Value) -> Snapshot {
    server.answer("/containers/json", json!([describe_container(changes)]));
    server.reply("/containers/one/json", Reply::Json(500, json!({})));
    read_snapshot(server).unwrap()
}

#[test]
fn a_count_above_the_listed_containers_shows_another_user_of_an_image() {
    for (counted, expected) in [(-1, InUse::No), (1, InUse::No), (2, InUse::Yes)] {
        let server = start_engine();
        let mut images = ["sha256:app", "sha256:old"].map(|id| describe_image(id, &[], 1, 0));
        images[0]["Containers"] = json!(counted);
        server.answer("/images/json", json!(images));
        let snapshot = read_with_a_user(&server, &json!({}));
        let image = &snapshot.images[0];
        assert_eq!(image.in_use, InUse::Yes);
        assert_eq!(image.used_elsewhere, expected, "{counted}");
    }
}

#[test]
fn a_count_above_the_listed_containers_shows_another_user_of_a_volume() {
    let named = json!({ "Type": "volume", "Name": "data" });
    let by_its_path = json!({ "Type": "bind", "Source": "/made/up" });
    for (counted, mount, expected) in [
        (-1, &named, InUse::No),
        (1, &named, InUse::No),
        (2, &named, InUse::Yes),
        (1, &by_its_path, InUse::Yes),
    ] {
        let server = start_engine();
        let usage = json!({ "Name": "data", "UsageData": { "RefCount": counted, "Size": 1 } });
        let usage = json!({ "TotalCount": 1, "Items": [usage] });
        let usage = json!({ "VolumeUsage": usage, "BuildCacheUsage": {} });
        server.answer("/system/df", usage);
        let snapshot = read_with_a_user(&server, &json!({ "Mounts": [mount] }));
        let volume = &snapshot.volumes[0];
        assert_eq!(volume.in_use, InUse::Yes);
        assert_eq!(volume.used_elsewhere, expected, "{counted} {mount}");
    }
}

#[test]
fn a_cluster_volume_with_a_known_user_may_have_others() {
    let in_a_cluster = json!({
        "Name": "data", "Driver": "made-up", "Mountpoint": "", "Labels": null,
        "Scope": "local", "Options": null, "ClusterVolume": { "ID": "made-up" }
    });
    let global = json!({
        "Name": "data", "Driver": "made-up", "Mountpoint": "", "Labels": null,
        "Scope": "global", "Options": null
    });
    for volume in [in_a_cluster, global] {
        let server = start_engine();
        server.answer("/volumes", json!({ "Volumes": [volume] }));
        let mount = json!({ "Type": "cluster", "Name": "data" });
        let snapshot = read_with_a_user(&server, &json!({ "Mounts": [mount] }));
        let volume = &snapshot.volumes[0];
        assert_eq!(volume.in_use, InUse::Yes);
        assert_eq!(volume.used_elsewhere, InUse::Unknown);
    }
}

#[test]
fn a_swarm_network_with_a_known_user_may_have_others() {
    let server = start_engine();
    let networks = json!([{ "Id": "net1", "Name": "shop", "Scope": "swarm" }]);
    server.answer("/networks", networks);
    let changes = json!({ "NetworkSettings": { "Networks": { "shop": {} } } });
    let snapshot = read_with_a_user(&server, &changes);
    let network = &snapshot.networks[0];
    assert_eq!(network.in_use, InUse::Yes);
    assert_eq!(network.used_elsewhere, InUse::Unknown);
}

#[test]
fn a_doubt_stays_beside_a_known_user() {
    let server = start_engine();
    let mounts = json!([{ "Type": "volume", "Name": "data" }, { "Type": "new" }]);
    let snapshot = read_with_a_user(&server, &json!({ "Mounts": mounts }));
    assert_eq!(snapshot.volumes[0].in_use, InUse::Yes);
    assert_eq!(snapshot.volumes[0].used_elsewhere, InUse::Unknown);
    assert_eq!(snapshot.images[0].used_elsewhere, InUse::Unknown);
    assert_eq!(snapshot.networks[0].used_elsewhere, InUse::No);
}
