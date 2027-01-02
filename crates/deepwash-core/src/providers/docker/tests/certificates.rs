use std::fs;

use serde_json::json;

use super::fixtures::Machine;
use crate::exec::EngineError;
use crate::model::CancelToken;
use crate::providers::docker::certificates::Certificates;
use crate::providers::docker::{EndpointError, Engine};

const REMOTE: &str = "tcp://prod.example:2376";
const AUTHORITY: &[u8] = include_bytes!("../../../../tests/fixtures/docker/made_up_authority.pem");

#[test]
fn a_context_brings_its_own_certificates() {
    let machine = Machine::new();
    machine.add_context("production", REMOTE);
    let endpoint = &machine.resolve_context("production").unwrap()[0];
    assert_eq!(endpoint.access.certificates, None);
    let folder = machine.settings().join("contexts").join("tls");
    let folder = folder.join("folder-0").join("docker");
    fs::create_dir_all(&folder).unwrap();
    let endpoint = &machine.resolve_context("production").unwrap()[0];
    let expected = Certificates::inside(&folder);
    assert_eq!(endpoint.access.certificates, Some(expected));
}

#[test]
fn a_named_host_uses_the_certificates_of_the_environment() {
    let mut machine = Machine::new();
    let endpoint = &machine.resolve_host(REMOTE).unwrap()[0];
    assert_eq!(endpoint.access.certificates, None);
    machine.environment.uses_tls = true;
    let endpoint = &machine.resolve_host(REMOTE).unwrap()[0];
    let expected = Certificates::inside(&machine.settings());
    assert_eq!(endpoint.access.certificates, Some(expected));
}

#[test]
fn a_context_that_does_not_check_the_server_is_refused() {
    let machine = Machine::new();
    let content = json!({
        "Name": "production",
        "Endpoints": { "docker": { "Host": REMOTE, "SkipTLSVerify": true } }
    });
    machine.write_context("production", &content.to_string());
    let error = machine.resolve_context("production").unwrap_err();
    assert!(matches!(error, EndpointError::UnusableContext { .. }));
}

#[test]
fn missing_certificates_are_not_taken_for_a_stopped_engine() {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let host = format!("tcp://{}", listener.local_addr().unwrap());
    drop(listener);
    let mut machine = Machine::new();
    machine.environment.uses_tls = true;
    let endpoint = &machine.resolve_host(&host).unwrap()[0];
    let connect = || {
        Engine::connect(endpoint, &CancelToken::new())
            .err()
            .unwrap()
    };
    let error = connect();
    assert!(matches!(error, EngineError::Unsupported { .. }), "{error}");
    fs::create_dir_all(machine.settings()).unwrap();
    fs::write(machine.settings().join("ca.pem"), AUTHORITY).unwrap();
    let error = connect();
    assert!(matches!(error, EngineError::NotRunning { .. }), "{error}");
}
