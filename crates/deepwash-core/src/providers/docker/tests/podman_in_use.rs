use serde_json::json;

use super::fake_engine::{FakeEngine, Reply};
use super::fixtures::connect;
use super::images::describe_image;
use super::in_use::{describe_container, fill_engine, list_image_uses, read_with_listed};
use crate::model::CancelToken;
use crate::providers::docker::{InUse, Snapshot};

const PROGRAM_REPORT: &str = r#"{"Volumes":[],"BuildCache":[]}"#;

pub fn start_podman() -> FakeEngine {
    start_podman_version("5.0.0")
}

fn start_podman_version(version: &str) -> FakeEngine {
    let server = FakeEngine::start("1.41");
    fill_engine(&server);
    let components = json!([{ "Name": "Podman Engine", "Version": version }]);
    server.answer(
        "/version",
        json!({ "ApiVersion": "1.41", "Components": components }),
    );
    server
}

pub fn read_podman(server: &FakeEngine) -> Snapshot {
    let mut engine = connect(server).unwrap();
    engine.ask_program = |_, _, _| Ok(PROGRAM_REPORT.into());
    engine.snapshot(&CancelToken::new()).unwrap()
}

#[test]
fn podman_writes_the_name_of_a_mounted_image_in_another_place() {
    let server = start_podman();
    let mount = json!({ "Type": "image", "Name": "", "Source": "localhost/tools:1" });
    let listed = describe_container(&json!({ "Mounts": [mount] }));
    server.answer("/containers/json", json!([listed]));
    server.reply("/containers/one/json", Reply::Json(500, json!({})));
    let snapshot = read_podman(&server);
    let mounted = snapshot.containers[0].mounted_images.as_ref().unwrap();
    assert_eq!(mounted[0].name, "localhost/tools:1");
    assert_eq!(list_image_uses(&snapshot), [InUse::Yes, InUse::Unknown]);
}

#[test]
fn a_podman_container_without_an_image_leaves_no_doubt() {
    let without_image = describe_container(&json!({ "Image": "", "ImageID": "sha256:" }));
    let server = start_podman();
    server.answer("/containers/json", json!([without_image]));
    server.reply("/containers/one/json", Reply::Json(500, json!({})));
    let snapshot = read_podman(&server);
    assert_eq!(snapshot.containers[0].image_id, None);
    assert_eq!(list_image_uses(&snapshot), [InUse::No; 2]);
    let unidentified = describe_container(&json!({ "ImageID": "" }));
    server.answer("/containers/json", json!([unidentified]));
    assert_eq!(list_image_uses(&read_podman(&server)), [InUse::Unknown; 2]);
    let snapshot = read_with_listed(&without_image);
    assert_eq!(list_image_uses(&snapshot), [InUse::Unknown; 2]);
}

#[test]
fn an_untagged_image_of_an_older_podman_may_be_needed_by_a_manifest_list() {
    for (version, expected) in [
        ("4.9.3", InUse::Unknown),
        ("3.4.4", InUse::Unknown),
        ("", InUse::Unknown),
        ("made up", InUse::Unknown),
        ("5.0.0", InUse::No),
        ("5.7.0-dev", InUse::No),
        ("10.0.0", InUse::No),
    ] {
        let snapshot = read_podman(&start_podman_version(version));
        assert_eq!(list_image_uses(&snapshot), [expected; 2], "{version}");
        let is_explained = snapshot.notes.iter().any(|note| note.contains("manifest"));
        assert_eq!(is_explained, expected == InUse::Unknown, "{version}");
    }
}

#[test]
fn an_older_podman_leaves_no_doubt_about_an_image_that_has_a_name_or_a_container() {
    let server = start_podman_version("4.9.3");
    let mut images = [
        describe_image("sha256:app", &[], 1, 0),
        describe_image("sha256:named", &["localhost/tools:1"], 1, 0),
        describe_image("sha256:counted", &[], 1, 0),
    ];
    images[2]["Containers"] = json!(1);
    server.answer("/images/json", json!(images));
    server.answer("/containers/json", json!([describe_container(&json!({}))]));
    server.reply("/containers/one/json", Reply::Json(500, json!({})));
    let snapshot = read_podman(&server);
    assert_eq!(
        list_image_uses(&snapshot),
        [InUse::Yes, InUse::No, InUse::Yes]
    );
    assert!(!snapshot.notes.iter().any(|note| note.contains("manifest")));
}
