use serde_json::json;

use super::fake_engine::{FakeEngine, Reply};
use super::fixtures::connect;
use super::in_use::{describe_container, fill_engine, list_image_uses, read_with_listed};
use crate::model::CancelToken;
use crate::providers::docker::{InUse, Snapshot};

const PROGRAM_REPORT: &str = r#"{"Volumes":[],"BuildCache":[]}"#;

fn start_podman() -> FakeEngine {
    let server = FakeEngine::start("1.41");
    fill_engine(&server);
    let components = json!([{ "Name": "Podman Engine", "Version": "5.0" }]);
    server.answer(
        "/version",
        json!({ "ApiVersion": "1.41", "Components": components }),
    );
    server
}

fn read_podman(server: &FakeEngine) -> Snapshot {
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
