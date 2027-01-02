use serde_json::{Value, json};

use super::fake_engine::Reply;
use super::fixtures::read_snapshot;
use super::images::describe_image;
use super::in_use::{IDENTIFIER, describe_container, list_image_uses, start_engine};
use crate::model::Size;
use crate::providers::docker::{InUse, Snapshot, UsedNames};

fn describe_inspected(mounts: &Value, asked: &Value) -> Value {
    json!({
        "Id": "one", "Name": "/one", "Image": "sha256:app", "Mounts": mounts,
        "State": { "Status": "exited" }, "NetworkSettings": { "Networks": {} },
        "HostConfig": { "Mounts": asked }
    })
}

fn read_both(listed_mounts: &Value, inspected: &Value) -> Snapshot {
    let server = start_engine();
    let listed = describe_container(&json!({ "Mounts": listed_mounts }));
    server.answer("/containers/json", json!([listed]));
    server.answer("/containers/one/json", inspected.clone());
    read_snapshot(&server).unwrap()
}

#[test]
fn a_mount_that_one_answer_leaves_unclear_is_not_settled_by_the_other() {
    let (new_kind, unnamed) = (json!([{ "Type": "new" }]), json!([{ "Type": "volume" }]));
    let nothing = json!([]);
    for (listed, inspected) in [
        (&new_kind, &nothing),
        (&nothing, &new_kind),
        (&unnamed, &nothing),
        (&nothing, &unnamed),
    ] {
        let snapshot = read_both(listed, &describe_inspected(inspected, &json!(null)));
        let volume = snapshot.volumes[0].in_use;
        assert_eq!(volume, InUse::Unknown, "{listed} {inspected}");
    }
    let snapshot = read_both(&new_kind, &describe_inspected(&nothing, &json!(null)));
    assert_eq!(list_image_uses(&snapshot), [InUse::Yes, InUse::Unknown]);
}

#[test]
fn a_volume_that_only_one_answer_shows_is_in_use() {
    let (shown, nothing) = (json!([{ "Type": "volume", "Name": "data" }]), json!([]));
    for (listed, inspected) in [(&shown, &nothing), (&nothing, &shown)] {
        let snapshot = read_both(listed, &describe_inspected(inspected, &json!(null)));
        assert_eq!(snapshot.volumes[0].in_use, InUse::Yes);
        assert_eq!(
            snapshot.containers[0].volumes,
            UsedNames::all(vec!["data".into()])
        );
    }
}

#[test]
fn a_volume_stays_in_use_beside_a_mount_that_is_not_understood() {
    let mounts = json!([{ "Type": "volume", "Name": "data" }, { "Type": "new" }]);
    let snapshot = read_both(&mounts, &describe_inspected(&json!(null), &json!(null)));
    assert_eq!(snapshot.volumes[0].in_use, InUse::Yes);
}

#[test]
fn what_was_asked_counts_when_the_mounts_are_missing() {
    let asked = json!([
        { "Type": "image", "Source": "tools:1" },
        { "Type": "volume", "Source": "data" }
    ]);
    for listed in [json!(null), json!([])] {
        let snapshot = read_both(&listed, &describe_inspected(&json!(null), &asked));
        assert_eq!(list_image_uses(&snapshot), [InUse::Yes, InUse::Unknown]);
        assert_eq!(snapshot.volumes[0].in_use, InUse::Yes, "{listed}");
    }
}

#[test]
fn an_image_identifier_is_recognised_without_its_prefix() {
    let server = start_engine();
    let id = format!("sha256:{IDENTIFIER}");
    let images = [&id, "sha256:old"].map(|id| describe_image(id, &[], 1, 0));
    server.answer("/images/json", json!(images));
    let listed = describe_container(&json!({ "ImageID": IDENTIFIER }));
    server.answer("/containers/json", json!([listed]));
    server.reply("/containers/one/json", Reply::Json(500, json!({})));
    let snapshot = read_snapshot(&server).unwrap();
    assert_eq!(list_image_uses(&snapshot), [InUse::Yes, InUse::No]);
    assert_eq!(snapshot.containers[0].image_id, Some(id));
}

#[test]
fn an_image_identifier_that_is_not_listed_makes_the_unused_ones_uncertain() {
    let mount = json!({ "Type": "image", "Name": format!("sha256:{IDENTIFIER}") });
    for changes in [
        json!({ "Mounts": [mount] }),
        json!({ "ImageID": IDENTIFIER }),
    ] {
        let server = start_engine();
        let listed = describe_container(&changes);
        server.answer("/containers/json", json!([listed]));
        server.reply("/containers/one/json", Reply::Json(500, json!({})));
        let snapshot = read_snapshot(&server).unwrap();
        assert_eq!(snapshot.images[1].in_use, InUse::Unknown, "{changes}");
        assert!(snapshot.notes.iter().any(|note| note.contains("images")));
    }
}

#[test]
fn a_container_that_replaces_another_during_the_inspections_counts() {
    let server = start_engine();
    let old = describe_container(&json!({ "Id": "old" }));
    let new = describe_container(&json!({
        "ImageID": "sha256:old",
        "Mounts": [{ "Type": "volume", "Name": "data" }],
        "NetworkSettings": { "Networks": { "shop": {} } }
    }));
    server.answer_once("/containers/json", json!([old]));
    server.answer("/containers/json", json!([new]));
    let mounts = json!([{ "Type": "volume", "Name": "data" }]);
    let mut inspected = describe_inspected(&mounts, &json!(null));
    inspected["Image"] = json!("sha256:old");
    inspected["SizeRw"] = json!(5);
    server.answer("/containers/one/json", inspected);
    let snapshot = read_snapshot(&server).unwrap();
    assert_eq!(list_image_uses(&snapshot), [InUse::No, InUse::Yes]);
    assert_eq!(snapshot.volumes[0].in_use, InUse::Yes);
    assert_eq!(snapshot.networks[0].in_use, InUse::Yes);
    let ids: Vec<&str> = snapshot
        .containers
        .iter()
        .map(|one| one.id.as_str())
        .collect();
    assert_eq!(ids, ["one"]);
    assert_eq!(snapshot.containers[0].writable_bytes, Size::Exact(5));
}

#[test]
fn a_container_that_appears_during_the_inspections_counts() {
    let server = start_engine();
    let new = describe_container(&json!({ "Mounts": [{ "Type": "volume", "Name": "data" }] }));
    server.answer_once("/containers/json", json!([]));
    server.answer("/containers/json", json!([new]));
    let snapshot = read_snapshot(&server).unwrap();
    assert_eq!(snapshot.volumes[0].in_use, InUse::Yes);
    assert_eq!(snapshot.containers.len(), 1);
}

#[test]
fn what_only_the_second_list_says_about_a_container_counts() {
    let read_changed = |mounts: Value| {
        let server = start_engine();
        server.answer_once("/containers/json", json!([describe_container(&json!({}))]));
        let changed = describe_container(&json!({ "Mounts": mounts }));
        server.answer("/containers/json", json!([changed]));
        server.reply("/containers/one/json", Reply::Json(500, json!({})));
        read_snapshot(&server).unwrap().volumes[0].in_use
    };
    let named = json!([{ "Type": "volume", "Name": "data" }]);
    assert_eq!(read_changed(named), InUse::Yes);
    assert_eq!(read_changed(json!([{ "Type": "volume" }])), InUse::Unknown);
}

#[test]
fn a_part_that_only_the_second_list_gives_is_an_answer() {
    let server = start_engine();
    let silent = describe_container(&json!({ "Mounts": null }));
    server.answer_once("/containers/json", json!([silent]));
    server.answer("/containers/json", json!([describe_container(&json!({}))]));
    server.reply("/containers/one/json", Reply::Json(500, json!({})));
    let snapshot = read_snapshot(&server).unwrap();
    assert_eq!(snapshot.volumes[0].in_use, InUse::No);
}

#[test]
fn each_asked_mount_counts_by_its_kind() {
    for (asked, expected) in [
        (json!({ "Type": "bind", "Source": "/made/up" }), InUse::Yes),
        (json!({ "Source": "data" }), InUse::Unknown),
        (json!({ "Type": "volume", "Source": "" }), InUse::No),
        (json!({ "Type": "tmpfs" }), InUse::No),
    ] {
        let inspected = describe_inspected(&json!([]), &json!([asked]));
        let snapshot = read_both(&json!([]), &inspected);
        assert_eq!(snapshot.volumes[0].in_use, expected, "{asked}");
    }
}

#[test]
fn a_container_that_goes_after_its_inspection_still_counts() {
    let server = start_engine();
    server.answer_once("/containers/json", json!([describe_container(&json!({}))]));
    let inspected = describe_inspected(&json!([]), &json!(null));
    server.answer("/containers/one/json", inspected);
    let snapshot = read_snapshot(&server).unwrap();
    assert_eq!(list_image_uses(&snapshot), [InUse::Yes, InUse::No]);
}
