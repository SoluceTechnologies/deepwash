use std::fs;
use std::path::PathBuf;

use super::fake_engine::FakeEngine;
use super::fixtures::{Machine, connect, list_names, make_host};
use crate::providers::docker::{EngineKind, keep_distinct_engines};

fn create_file(machine: &Machine, name: &str) -> PathBuf {
    let file = machine.folder.path().join(name);
    fs::write(&file, "").unwrap();
    file
}

#[test]
fn docker_and_podman_sockets_give_two_endpoints() {
    let mut machine = Machine::new();
    let docker = make_host(&create_file(&machine, "docker.sock"));
    let podman = make_host(&create_file(&machine, "podman.sock"));
    machine.environment.default_host = docker.clone();
    machine.add_standard_socket("docker", EngineKind::Docker, docker);
    machine.add_standard_socket("podman", EngineKind::Podman, podman);
    let endpoints = machine.resolve().unwrap();
    assert_eq!(list_names(&endpoints), ["default", "podman"]);
    assert_eq!(endpoints[0].kind, EngineKind::Docker);
    assert_eq!(endpoints[1].kind, EngineKind::Podman);
    assert!(endpoints.iter().all(|endpoint| endpoint.local));
}

#[test]
fn same_socket_is_listed_once() {
    let mut machine = Machine::new();
    let socket = create_file(&machine, "docker.sock");
    let folder = socket.parent().unwrap();
    let other_spelling = folder.join("..").join(folder.file_name().unwrap());
    let other_spelling = other_spelling.join("docker.sock");
    machine.add_context("work", &make_host(&socket));
    machine.use_context("work");
    machine.add_standard_socket("docker", EngineKind::Docker, make_host(&other_spelling));
    assert_eq!(list_names(&machine.resolve().unwrap()), ["work"]);
}

#[cfg(unix)]
#[test]
fn a_link_to_a_socket_is_the_same_engine() {
    let mut machine = Machine::new();
    let podman = create_file(&machine, "podman.sock");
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
    let first = make_host(&create_file(&machine, "first.sock"));
    let second = make_host(&create_file(&machine, "second.sock"));
    machine.add_context("podman", &first);
    machine.use_context("podman");
    machine.add_standard_socket("podman", EngineKind::Podman, second.clone());
    let endpoints = machine.resolve().unwrap();
    assert_eq!(list_names(&endpoints), ["podman", second.as_str()]);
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
