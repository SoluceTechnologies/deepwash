use std::path::PathBuf;

use serde_json::json;

use super::fixtures::{Machine, describe_context, name_local_host};
use crate::platform::VariableLookup;
use crate::providers::docker::{DockerEnv, EndpointError};

const LOCAL: &str = if cfg!(windows) {
    "npipe:////./pipe/engine"
} else {
    "unix:///made/up/engine"
};

pub fn read_environment(variables: &[(&str, &str)]) -> DockerEnv {
    let lookup: VariableLookup = &|name| {
        let found = variables.iter().find(|(known, _)| *known == name);
        found.map(|(_, value)| value.into())
    };
    DockerEnv::read(lookup)
}

#[test]
fn an_empty_docker_host_is_no_docker_host() {
    let environment = read_environment(&[("DOCKER_HOST", ""), ("DOCKER_CONTEXT", "")]);
    assert_eq!(environment.host, None);
    assert_eq!(environment.context, None);
    let environment = read_environment(&[("DOCKER_HOST", LOCAL), ("DOCKER_CONTEXT", "work")]);
    assert_eq!(environment.host.as_deref(), Some(LOCAL));
    assert_eq!(environment.context.as_deref(), Some("work"));
}

#[test]
fn the_settings_folder_follows_docker_config() {
    let home = if cfg!(windows) { "USERPROFILE" } else { "HOME" };
    let environment = read_environment(&[(home, "homes")]);
    let usual = PathBuf::from("homes").join(".docker");
    assert_eq!(environment.settings_folder, Some(usual.clone()));
    let environment = read_environment(&[(home, "homes"), ("DOCKER_CONFIG", "")]);
    assert_eq!(environment.settings_folder, Some(usual));
    let environment = read_environment(&[(home, "homes"), ("DOCKER_CONFIG", "elsewhere")]);
    assert_eq!(environment.settings_folder, Some("elsewhere".into()));
    assert_eq!(environment.certificate_folder, Some("elsewhere".into()));
    assert_eq!(read_environment(&[]).settings_folder, None);
}

#[test]
fn contexts_are_read_from_the_settings_folder_only() {
    let machine = Machine::new();
    machine.add_context("work", LOCAL);
    machine.use_context("work");
    assert_eq!(machine.resolve().unwrap()[0].host, LOCAL);
    let mut elsewhere = Machine::new();
    assert!(matches!(elsewhere.resolve(), Err(EndpointError::NoneFound)));
    elsewhere.environment.settings_folder = Some(machine.settings());
    assert_eq!(elsewhere.resolve().unwrap()[0].host, LOCAL);
}

#[test]
fn a_context_is_found_by_the_name_written_in_its_file() {
    let machine = Machine::new();
    machine.write_context("work", &describe_context("other", LOCAL));
    machine.write_context("zzz", &describe_context("work", &name_local_host("right")));
    let endpoints = machine.resolve_context("work").unwrap();
    assert_eq!(endpoints[0].host, name_local_host("right"));
}

#[test]
fn an_unknown_context_is_named_in_the_error() {
    let machine = Machine::new();
    machine.add_context("work", LOCAL);
    let error = machine.resolve_context("wrok\u{1b}[2J").unwrap_err();
    assert!(matches!(error, EndpointError::UnknownContext { .. }));
    assert!(error.to_string().contains("wrok"));
    assert!(!error.to_string().contains('\u{1b}'));
    machine.use_context("gone");
    let error = machine.resolve().unwrap_err();
    assert!(matches!(error, EndpointError::UnknownContext { name } if name == "gone"));
}

#[test]
fn a_damaged_context_is_reported_only_when_it_may_be_the_wanted_one() {
    let machine = Machine::new();
    machine.write_context("damaged", "{ \"Name\": \"wor");
    machine.add_context("work", LOCAL);
    assert_eq!(machine.resolve_context("work").unwrap()[0].host, LOCAL);
    let error = machine.resolve_context("lost").unwrap_err();
    assert!(matches!(error, EndpointError::UnreadableSettings { .. }));
    assert!(error.to_string().contains("meta.json"));
}

#[test]
fn a_context_without_a_docker_engine_is_refused() {
    let machine = Machine::new();
    let content = json!({ "Name": "cluster", "Endpoints": { "kubernetes": {} } });
    machine.write_context("cluster", &content.to_string());
    let error = machine.resolve_context("cluster").unwrap_err();
    assert!(matches!(error, EndpointError::UnusableContext { .. }));
}

#[test]
fn two_files_that_describe_one_context_are_refused() {
    let machine = Machine::new();
    machine.add_context("work", LOCAL);
    machine.add_context("work", &name_local_host("another"));
    let error = machine.resolve_context("work").unwrap_err();
    assert!(matches!(error, EndpointError::UnusableContext { .. }));
}

#[test]
fn damaged_settings_never_lead_to_the_usual_engine() {
    let machine = Machine::new();
    for content in ["{ \"currentContext\": ", "[]", "{ \"currentContext\": 3 }"] {
        machine.write_settings(content);
        let error = machine.resolve().unwrap_err();
        assert!(
            matches!(error, EndpointError::UnreadableSettings { .. }),
            "{content}"
        );
    }
}

#[test]
fn a_very_long_or_strange_name_is_only_compared() {
    let machine = Machine::new();
    let long = "x".repeat(100_000);
    for name in [long.as_str(), "../../etc", "a\u{0}b", "\u{202e}nibaf", " "] {
        machine.add_context(name, LOCAL);
        let endpoints = machine.resolve_context(name).unwrap();
        assert_eq!((endpoints[0].name.as_str(), endpoints.len()), (name, 1));
    }
}

#[cfg(target_os = "linux")]
#[test]
fn a_pipe_in_the_place_of_the_settings_is_reported_and_never_waited_for() {
    use std::sync::mpsc;
    use std::thread;
    use std::time::Duration;

    let machine = Machine::new();
    machine.write_settings("{}");
    crate::test_pipe::replace_by_a_pipe(&machine.settings().join("config.json"));
    let (sender, receiver) = mpsc::channel();
    thread::spawn(move || sender.send(machine.resolve()));
    let answer = receiver.recv_timeout(Duration::from_secs(20));
    let error = answer.expect("the settings are waited for").unwrap_err();
    assert!(matches!(error, EndpointError::UnreadableSettings { .. }));
}
