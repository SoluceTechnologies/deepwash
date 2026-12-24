use serde_json::{Value, json};

use super::fake_engine::Reply;
use super::fixtures::read_snapshot;
use super::in_use::{describe_container, start_engine};
use crate::providers::docker::{InUse, Snapshot, UsedNames};

const FOLDER: &str = "/var/lib/docker/volumes/data/_data";
const WINDOWS_FOLDER: &str = r"C:\ProgramData\docker\volumes\data\_data";

fn read_with_folder(folder: &str, mount: &Value) -> Snapshot {
    let server = start_engine();
    let volumes = [("data", folder), ("without-folder", "")].map(|(name, folder)| {
        json!({
            "Name": name, "Driver": "local", "Mountpoint": folder, "Labels": null,
            "Scope": "local", "Options": null
        })
    });
    server.answer("/volumes", json!({ "Volumes": volumes }));
    let listed = describe_container(&json!({ "Mounts": [mount] }));
    server.answer("/containers/json", json!([listed]));
    server.reply("/containers/one/json", Reply::Json(500, json!({})));
    read_snapshot(&server).unwrap()
}

fn list_uses(snapshot: &Snapshot) -> Vec<InUse> {
    let volumes = snapshot.volumes.iter();
    volumes.map(|volume| volume.in_use).collect()
}

#[test]
fn a_volume_is_in_use_when_its_folder_is_mounted_by_its_path() {
    for (folder, source) in [
        (FOLDER, FOLDER),
        (FOLDER, "/var/lib/docker/volumes/data/_data/inside"),
        (FOLDER, "/var/lib/docker/volumes/"),
        (FOLDER, "/"),
        ("/", "/srv"),
        (WINDOWS_FOLDER, r"c:\programdata\docker\volumes\data"),
    ] {
        let mount = json!({ "Type": "bind", "Source": source });
        let snapshot = read_with_folder(folder, &mount);
        assert_eq!(list_uses(&snapshot), [InUse::Yes, InUse::No], "{source}");
        let used = &snapshot.containers[0].volumes.known;
        assert_eq!(used[..], ["data"], "{source}");
    }
}

#[test]
fn a_folder_beside_a_volume_uses_nothing() {
    for source in [
        "/var/lib/docker/volumes/data2/_data",
        "/var/lib/docker/volumes/data/_data2",
        "/srv",
    ] {
        let mount = json!({ "Type": "bind", "Source": source });
        let snapshot = read_with_folder(FOLDER, &mount);
        assert_eq!(list_uses(&snapshot), [InUse::No; 2], "{source}");
        assert_eq!(snapshot.containers[0].volumes, UsedNames::all(Vec::new()));
        assert!(!snapshot.notes.iter().any(|note| note.contains("volumes")));
    }
}

#[test]
fn a_folder_or_a_volume_that_is_not_named_leaves_the_volumes_uncertain() {
    for kind in ["bind", "volume"] {
        let snapshot = read_with_folder(FOLDER, &json!({ "Type": kind }));
        assert_eq!(list_uses(&snapshot), [InUse::Unknown; 2], "{kind}");
        let volumes = &snapshot.containers[0].volumes;
        assert_eq!(*volumes, UsedNames::nothing_known(), "{kind}");
    }
}

#[test]
fn a_volume_that_is_not_listed_makes_the_unused_ones_uncertain() {
    let mount = json!({ "Type": "volume", "Name": "gone" });
    let snapshot = read_with_folder(FOLDER, &mount);
    assert_eq!(list_uses(&snapshot), [InUse::Unknown; 2]);
}
