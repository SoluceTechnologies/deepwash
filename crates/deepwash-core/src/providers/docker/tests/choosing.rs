use std::net::TcpListener;

use super::fixtures::{Machine, list_names, make_host};
use crate::providers::docker::{EndpointError, EndpointRequest, EngineKind, resolve};

const REMOTE: &str = "tcp://prod.example:2375";
const LOCAL: &str = "unix:///made/up/engine.sock";

fn assert_remote_refused(machine: &Machine, expected_name: &str) {
    match machine.resolve() {
        Err(EndpointError::RemoteNotNamed { name, .. }) => assert_eq!(name, expected_name),
        other => panic!("expected a refusal, got {other:?}"),
    }
}

#[test]
fn remote_docker_host_is_refused_unless_named() {
    let mut machine = Machine::new();
    machine.environment.host = Some(REMOTE.into());
    assert_remote_refused(&machine, "default");
    let named = machine.resolve_host(REMOTE).unwrap();
    assert_eq!(named.len(), 1);
    assert_eq!((named[0].host.as_str(), named[0].local), (REMOTE, false));
}

#[test]
fn choosing_an_engine_never_connects() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    listener.set_nonblocking(true).unwrap();
    let host = format!("tcp://{}", listener.local_addr().unwrap());
    let mut machine = Machine::new();
    machine.environment.host = Some(host.clone());
    assert_remote_refused(&machine, "default");
    machine.resolve_host(&host).unwrap();
    let nobody_came = listener.accept().unwrap_err();
    assert_eq!(nobody_came.kind(), std::io::ErrorKind::WouldBlock);
}

#[test]
fn remote_current_context_is_refused_unless_named() {
    let mut machine = Machine::new();
    machine.add_context("production", REMOTE);
    machine.use_context("production");
    assert_remote_refused(&machine, "production");
    machine.write_settings("{}");
    machine.environment.context = Some("production".into());
    assert_remote_refused(&machine, "production");
}

#[test]
fn a_remote_engine_is_refused_even_when_a_local_one_exists() {
    let mut machine = Machine::new();
    let socket = machine.folder.path().join("docker.sock");
    std::fs::write(&socket, "").unwrap();
    machine.add_standard_socket("docker", EngineKind::Docker, make_host(&socket));
    machine.environment.host = Some(REMOTE.into());
    assert_remote_refused(&machine, "default");
}

#[test]
fn named_context_is_accepted() {
    let machine = Machine::new();
    machine.add_context("production", REMOTE);
    let endpoints = machine.resolve_context("production").unwrap();
    assert_eq!(list_names(&endpoints), ["production"]);
    assert_eq!(endpoints[0].host, REMOTE);
    assert!(!endpoints[0].local);
}

#[test]
fn the_default_context_does_not_name_the_remote_engine_of_docker_host() {
    let mut machine = Machine::new();
    machine.environment.host = Some(REMOTE.into());
    let refusal = machine.resolve_context("default").unwrap_err();
    assert!(matches!(refusal, EndpointError::RemoteNotNamed { .. }));
    assert!(
        refusal
            .to_string()
            .contains("--host tcp://prod.example:2375")
    );
}

#[test]
fn the_engine_is_chosen_in_the_order_of_the_docker_program() {
    let mut machine = Machine::new();
    machine.add_context("from-settings", "unix:///from/settings.sock");
    machine.add_context("from-variable", "unix:///from/variable.sock");
    machine.use_context("from-settings");
    assert_eq!(machine.resolve().unwrap()[0].name, "from-settings");
    machine.environment.context = Some("from-variable".into());
    assert_eq!(machine.resolve().unwrap()[0].name, "from-variable");
    machine.environment.host = Some(LOCAL.into());
    let chosen = &machine.resolve().unwrap()[0];
    assert_eq!(
        (chosen.name.as_str(), chosen.host.as_str()),
        ("default", LOCAL)
    );
    let named = &machine.resolve_context("from-settings").unwrap()[0];
    assert_eq!(named.host, "unix:///from/settings.sock");
}

#[test]
fn a_context_and_a_host_together_are_refused() {
    let machine = Machine::new();
    let request = EndpointRequest {
        context: Some("a".into()),
        host: Some(LOCAL.into()),
    };
    let refusal = resolve(&request, &machine.environment).unwrap_err();
    assert!(matches!(refusal, EndpointError::ContextAndHost));
}

#[test]
fn an_empty_name_never_means_the_usual_engine() {
    let machine = Machine::new();
    for host in ["", " "] {
        let refusal = machine.resolve_host(host).unwrap_err();
        assert!(matches!(refusal, EndpointError::InvalidAddress { .. }));
    }
    let refusal = machine.resolve_context("").unwrap_err();
    assert!(matches!(refusal, EndpointError::UnknownContext { .. }));
}

#[test]
fn an_engine_that_was_not_chosen_is_listed_only_when_it_exists() {
    let mut machine = Machine::new();
    assert!(matches!(machine.resolve(), Err(EndpointError::NoneFound)));
    let missing = machine.folder.path().join("missing.sock");
    machine.add_standard_socket("podman", EngineKind::Podman, make_host(&missing));
    assert!(matches!(machine.resolve(), Err(EndpointError::NoneFound)));
    machine.environment.host = Some(LOCAL.into());
    assert_eq!(list_names(&machine.resolve().unwrap()), ["default"]);
}
