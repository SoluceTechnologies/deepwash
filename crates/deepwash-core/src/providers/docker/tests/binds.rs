use serde_json::{Value, json};

use super::fixtures::read_snapshot;
use super::in_use::{describe_container, start_engine};
use crate::providers::docker::{InUse, Snapshot};

fn read_with_binds(folder: &str, binds: &Value) -> Snapshot {
    let server = start_engine();
    let volumes = [("data", folder), ("other", "/somewhere/else")].map(|(name, folder)| {
        json!({
            "Name": name, "Driver": "local", "Mountpoint": folder, "Labels": null,
            "Scope": "local", "Options": null
        })
    });
    server.answer("/volumes", json!({ "Volumes": volumes }));
    server.answer("/containers/json", json!([describe_container(&json!({}))]));
    let inspected = json!({
        "Id": "one", "Name": "/one", "Image": "sha256:app", "Mounts": [],
        "State": { "Status": "exited" }, "NetworkSettings": { "Networks": {} },
        "HostConfig": { "Binds": binds }
    });
    server.answer("/containers/one/json", inspected);
    read_snapshot(&server).unwrap()
}

fn list_uses(snapshot: &Snapshot) -> Vec<InUse> {
    let volumes = snapshot.volumes.iter();
    volumes.map(|volume| volume.in_use).collect()
}

#[test]
fn a_bind_that_the_mounts_do_not_show_is_a_use() {
    let (unix, windows) = ("/made/up/data", r"C:\made\up\data");
    for (folder, bind) in [
        (unix, "data:/x"),
        (unix, "data:/x:ro"),
        (unix, "/made/up/data:/x"),
        (unix, "/made/up/data/inside:/x:ro,z"),
        (windows, r"C:\made\up\data:C:\x"),
        (windows, r"c:/made/up:/x:ro"),
        (windows, r"data:C:\x"),
    ] {
        let snapshot = read_with_binds(folder, &json!([bind]));
        assert_eq!(list_uses(&snapshot), [InUse::Yes, InUse::No], "{bind}");
    }
}

#[test]
fn an_ordinary_bind_leaves_no_doubt() {
    for binds in [
        json!(null),
        json!([]),
        json!(["/srv:/x"]),
        json!([r"D:\srv:/x"]),
        json!(["/x"]),
    ] {
        let snapshot = read_with_binds("/made/up/data", &binds);
        assert_eq!(list_uses(&snapshot), [InUse::No; 2], "{binds}");
        assert!(!snapshot.notes.iter().any(|note| note.contains("volumes")));
    }
}

#[test]
fn a_bind_that_names_no_listed_volume_is_a_doubt() {
    for bind in ["gone:/x", "1:/x", ":/x"] {
        let snapshot = read_with_binds("/made/up/data", &json!([bind]));
        assert_eq!(list_uses(&snapshot), [InUse::Unknown; 2], "{bind}");
    }
}
