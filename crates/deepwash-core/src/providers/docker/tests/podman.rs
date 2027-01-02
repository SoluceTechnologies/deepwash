use serde_json::{Value, json};

use super::fake_engine::FakeEngine;
use super::fixtures::{connect, read_snapshot};
use super::images::describe_image;
use crate::exec::EngineOps;
use crate::model::{CancelToken, Size};
use crate::providers::docker::{EngineKind, keep_distinct_engines};

const REPORT: &str = include_str!("../../../../tests/fixtures/docker/program_report.json");

pub fn start_podman() -> FakeEngine {
    let server = FakeEngine::start("1.41");
    let components = json!([{ "Name": "Podman Engine", "Version": "5.0" }]);
    server.answer(
        "/version",
        json!({ "ApiVersion": "1.41", "Version": "5.0", "Components": components }),
    );
    server
}

#[test]
fn the_shared_size_that_podman_never_computes_is_unknown() {
    let server = start_podman();
    let image = describe_image("sha256:1", &["localhost/app:1"], 900, 0);
    server.answer("/images/json", json!([image]));
    let snapshot = read_snapshot(&server).unwrap();
    assert_eq!(snapshot.endpoint.kind, EngineKind::Podman);
    assert_eq!(snapshot.images[0].size, Size::Exact(900));
    assert_eq!(snapshot.images[0].shared, Size::Unknown);
}

#[test]
fn podman_never_has_a_build_cache_even_when_it_says_that_it_is_empty() {
    let server = start_podman();
    let volume = json!({
        "Name": "data", "Driver": "local", "Mountpoint": "/made/up", "Labels": {},
        "Scope": "local", "Options": {}
    });
    server.answer("/volumes", json!({ "Volumes": [volume] }));
    let mut engine = connect(&server).unwrap();
    engine.ask_program = |_, _, _| Ok(REPORT.into());
    let snapshot = engine.snapshot(&CancelToken::new()).unwrap();
    assert_eq!(snapshot.cache, None);
    assert_eq!(snapshot.volumes[0].size, Size::Estimated(1_093_000_000));
    assert!(snapshot.notes.is_empty(), "{:?}", snapshot.notes);
}

#[test]
fn podman_is_known_by_its_storage_and_never_by_its_identifier() {
    let servers = [start_podman(), start_podman()];
    let engines = servers.each_ref().map(|server| connect(server).unwrap());
    assert_eq!(keep_distinct_engines(engines.into()).len(), 2);
    let engine = connect(&servers[0]).unwrap();
    let shown = engine.read_identity().unwrap();
    servers[0].identify("made-up-for-this-question");
    assert!(shown.is_some());
    assert_eq!(engine.read_identity().unwrap(), shown);
    servers[0].store_in("/another/storage");
    assert_ne!(engine.read_identity().unwrap(), shown);
}

#[test]
fn the_default_network_of_podman_is_marked() {
    let server = start_podman();
    let names = ["podman", "bridge", "shop"];
    let networks: Vec<Value> = names
        .iter()
        .map(|name| json!({ "Id": name, "Name": name }))
        .collect();
    server.answer("/networks", json!(networks));
    let networks = read_snapshot(&server).unwrap().networks;
    let builtin: Vec<bool> = networks.iter().map(|network| network.builtin).collect();
    assert_eq!(builtin, [true, true, false]);
}
