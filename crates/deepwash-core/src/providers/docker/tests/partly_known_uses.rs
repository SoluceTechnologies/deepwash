use std::time::SystemTime;

use serde_json::{Value, json};

use super::fake_engine::{FakeEngine, Reply};
use super::fixtures::read_snapshot;
use super::images::describe_image;
use super::in_use::{describe_container, start_engine};
use crate::model::{Item, State};
use crate::providers::docker::plan::{DockerOpts, build};

const OPTIONS: DockerOpts = DockerOpts {
    stopped_days: 7,
    cache_days: 7,
    all: false,
};

fn describe_user(id: &str, state: &str, changes: &Value) -> Value {
    let mut container = describe_container(changes);
    container["Id"] = json!(id);
    container["State"] = json!(state);
    container
}

fn plan_containers(server: &FakeEngine, containers: &[Value]) -> Vec<Item> {
    server.answer("/containers/json", json!(containers));
    for container in containers {
        let id = container["Id"].as_str().unwrap();
        server.reply(
            &format!("/containers/{id}/json"),
            Reply::Json(500, json!({})),
        );
    }
    let snapshot = read_snapshot(server).unwrap();
    build(&snapshot, SystemTime::now(), &OPTIONS).items
}

fn assert_protected_by(items: &[Item], beginning: &str, container: &str) {
    let mut items = items.iter();
    let item = items.find(|item| item.id.starts_with(beginning)).unwrap();
    let State::Protected(reason) = &item.state else {
        panic!("{beginning}: {:?}", item.state);
    };
    assert!(reason.contains(container), "{beginning}: {reason}");
}

#[test]
fn a_running_container_protects_what_it_names_beside_a_mount_that_is_not_understood() {
    let (data, new_kind) = (
        json!({ "Type": "volume", "Name": "data" }),
        json!({ "Type": "new" }),
    );
    let by_its_path = json!({ "Type": "bind", "Source": "/made/up" });
    let unnamed = json!({ "Type": "bind" });
    for mounts in [
        json!([data, new_kind]),
        json!([data, unnamed]),
        json!([by_its_path, new_kind]),
    ] {
        let containers = [
            describe_user("one", "exited", &json!({ "Mounts": [data] })),
            describe_user("two", "running", &json!({ "Mounts": mounts })),
        ];
        let items = plan_containers(&start_engine(), &containers);
        assert_protected_by(&items, "volume:data", "'two'");
    }
}

#[test]
fn a_running_container_protects_its_network_beside_one_that_is_not_listed() {
    let known = json!({ "NetworkSettings": { "Networks": { "shop": {} } } });
    let partly = json!({ "NetworkSettings": { "Networks": { "shop": {}, "gone": {} } } });
    let unnamed = json!({ "NetworkSettings": { "Networks": { "shop": {}, "": {} } } });
    for changes in [partly, unnamed] {
        let containers = [
            describe_user("one", "exited", &known),
            describe_user("two", "running", &changes),
        ];
        let items = plan_containers(&start_engine(), &containers);
        assert_protected_by(&items, "network:net1", "'two'");
    }
}

#[test]
fn a_running_container_protects_a_mounted_image_beside_a_mount_that_is_not_understood() {
    let old = json!({ "Type": "image", "Name": "sha256:old" });
    let containers = [
        describe_user("one", "exited", &json!({ "ImageID": "sha256:old" })),
        describe_user(
            "two",
            "running",
            &json!({ "Mounts": [old, { "Type": "new" }] }),
        ),
    ];
    let items = plan_containers(&start_engine(), &containers);
    assert_protected_by(&items, "image:sha256:old", "'two'");
}

#[test]
fn a_user_that_the_engine_counts_is_not_called_unlisted_beside_an_unclear_container() {
    let server = start_engine();
    let mut images = ["sha256:app", "sha256:old"].map(|id| describe_image(id, &[], 1, 0));
    images[1]["Containers"] = json!(1);
    server.answer("/images/json", json!(images));
    let usage = json!({ "Name": "data", "UsageData": { "RefCount": 1, "Size": 1 } });
    let usage = json!({ "TotalCount": 1, "Items": [usage] });
    let usage = json!({ "VolumeUsage": usage, "BuildCacheUsage": {} });
    server.answer("/system/df", usage);
    let gone = json!({ "Type": "volume", "Name": "gone" });
    for (changes, unclear, clear) in [
        (
            json!({ "ImageID": "sha256:gone" }),
            "image:sha256:old",
            "volume:data",
        ),
        (
            json!({ "Mounts": [gone] }),
            "volume:data",
            "image:sha256:old",
        ),
    ] {
        let items = plan_containers(&server, &[describe_user("one", "exited", &changes)]);
        assert_protected_by(&items, unclear, "maybe a container in this list");
        assert_protected_by(&items, clear, "other than the containers in this list");
    }
    let clear = describe_user("one", "exited", &json!({}));
    let items = plan_containers(&server, &[clear]);
    for id in ["image:sha256:old", "volume:data"] {
        assert_protected_by(&items, id, "other than the containers in this list");
    }
}

#[test]
fn a_source_of_settings_is_not_called_unlisted_beside_an_unclear_container() {
    let server = start_engine();
    let networks = json!([
        { "Id": "net1", "Name": "settings", "ConfigOnly": true },
        { "Id": "net2", "Name": "child", "ConfigFrom": { "Network": "settings" } }
    ]);
    server.answer("/networks", networks);
    let changes = json!({ "NetworkSettings": { "Networks": { "gone": {} } } });
    let items = plan_containers(&server, &[describe_user("one", "exited", &changes)]);
    assert_protected_by(&items, "network:net1", "maybe a container in this list");
}
