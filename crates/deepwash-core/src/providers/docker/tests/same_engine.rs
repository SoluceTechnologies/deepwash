use super::fake_engine::FakeEngine;
#[cfg(unix)]
use super::fixtures::make_host;
use super::fixtures::{Machine, connect, list_names};
use crate::providers::docker::{EngineKind, keep_distinct_engines};

fn spell_differently(host: &str) -> String {
    if cfg!(windows) {
        return host.replace("deepwash", "DEEPWASH");
    }
    let (folder, name) = host.rsplit_once('/').unwrap();
    format!("{folder}/./{name}")
}

#[test]
fn docker_and_podman_sockets_give_two_endpoints() {
    let mut machine = Machine::new();
    let (docker, podman) = (FakeEngine::start("1.57"), FakeEngine::start("1.41"));
    machine.environment.default_host = docker.host.clone();
    machine.add_standard_socket("docker", EngineKind::Docker, docker.host.clone());
    machine.add_standard_socket("podman", EngineKind::Podman, podman.host.clone());
    let endpoints = machine.resolve().unwrap();
    assert_eq!(list_names(&endpoints), ["default", "podman"]);
    assert_eq!(endpoints[0].kind, EngineKind::Docker);
    assert_eq!(endpoints[1].kind, EngineKind::Podman);
    assert!(endpoints.iter().all(|endpoint| endpoint.local));
}

#[test]
fn same_socket_is_listed_once() {
    let mut machine = Machine::new();
    let server = FakeEngine::start("1.57");
    let other_spelling = spell_differently(&server.host);
    assert_ne!(other_spelling, server.host);
    machine.add_context("work", &server.host);
    machine.use_context("work");
    machine.add_standard_socket("docker", EngineKind::Docker, other_spelling);
    assert_eq!(list_names(&machine.resolve().unwrap()), ["work"]);
}

#[cfg(unix)]
#[test]
fn a_link_to_a_socket_is_the_same_engine() {
    let mut machine = Machine::new();
    let podman = machine.folder.path().join("podman.sock");
    std::fs::write(&podman, "").unwrap();
    let link = machine.folder.path().join("docker.sock");
    std::os::unix::fs::symlink(&podman, &link).unwrap();
    machine.environment.default_host = make_host(&link);
    machine.add_standard_socket("podman", EngineKind::Podman, make_host(&podman));
    let endpoints = machine.resolve().unwrap();
    assert_eq!(list_names(&endpoints), ["default"]);
    assert_eq!(endpoints[0].kind, EngineKind::Podman);
}

#[test]
fn two_engines_never_share_a_name() {
    let mut machine = Machine::new();
    let (first, second) = (FakeEngine::start("1.57"), FakeEngine::start("1.41"));
    machine.add_context("podman", &first.host);
    machine.use_context("podman");
    machine.add_standard_socket("podman", EngineKind::Podman, second.host.clone());
    let endpoints = machine.resolve().unwrap();
    assert_eq!(list_names(&endpoints), ["podman", second.host.as_str()]);
}

#[test]
fn two_addresses_that_give_the_same_identifier_are_one_engine() {
    let (first, second) = (FakeEngine::start("1.57"), FakeEngine::start("1.57"));
    let other = FakeEngine::start("1.57");
    other.answer("/info", serde_json::json!({ "ID": "another-identifier" }));
    let unknown = FakeEngine::start("1.57");
    unknown.answer("/info", serde_json::json!({ "ID": "" }));
    let unknown_too = FakeEngine::start("1.57");
    unknown_too.answer("/info", serde_json::json!({}));
    let servers = [&first, &second, &other, &unknown, &unknown_too];
    let engines = servers.map(|server| connect(server).unwrap());
    let kept = keep_distinct_engines(engines.into());
    let hosts: Vec<&str> = kept
        .iter()
        .map(|engine| engine.endpoint().host.as_str())
        .collect();
    let expected = [&first, &other, &unknown, &unknown_too].map(|server| server.host.as_str());
    assert_eq!(hosts, expected);
}
