use std::ffi::OsStr;
use std::process::Command;

use crate::exec::probe::docker::{changes_docker, find_risky_docker_argument, isolate_docker};

const HOST: [&str; 2] = ["--host", "unix:///made/up.sock"];
const QUESTION: [&str; 5] = ["system", "df", "--verbose", "--format", "{{json .}}"];

fn is_accepted(arguments: &[&str]) -> bool {
    let arguments: Vec<&OsStr> = arguments.iter().map(OsStr::new).collect();
    find_risky_docker_argument(&arguments).is_none()
}

#[test]
fn only_the_question_about_disk_usage_is_accepted() {
    assert!(is_accepted(&[&HOST[..], &QUESTION].concat()));
    let with_certificates = [
        &HOST[..],
        &["--tlsverify", "--tlscacert", "a", "--tlscert", "b"],
        &["--tlskey", "c"],
        &QUESTION,
    ];
    assert!(is_accepted(&with_certificates.concat()));
    for refused in [
        ["system", "prune", "--force"].as_slice(),
        &["system", "df"],
        &["system", "df", "--verbose", "--format", "json"],
        &[
            "--config",
            "folder",
            "system",
            "df",
            "--verbose",
            "--format",
            "{{json .}}",
        ],
        &[
            "system",
            "df",
            "--verbose",
            "--format",
            "{{json .}}",
            "extra",
        ],
        &["volume", "rm", "a", "b", "c"],
        &[],
    ] {
        assert!(!is_accepted(&[&HOST[..], refused].concat()), "{refused:?}");
    }
}

#[test]
fn the_docker_program_is_never_started_without_an_address() {
    assert!(!is_accepted(&QUESTION));
    assert!(!is_accepted(&[&["--tlsverify"], &QUESTION[..]].concat()));
    assert!(!is_accepted(&["--host"]));
}

#[test]
fn variables_that_lead_docker_elsewhere_are_recognised() {
    for name in [
        "DOCKER_HOST",
        "docker_context",
        "DOCKER_API_VERSION",
        "HTTPS_PROXY",
        "all_proxy",
    ] {
        assert!(changes_docker(OsStr::new(name)), "{name}");
    }
    for name in ["PATH", "HOME", "MY_DOCKER_HOST"] {
        assert!(!changes_docker(OsStr::new(name)), "{name}");
    }
}

#[test]
fn docker_reads_no_settings_that_could_start_a_program() {
    let mut command = Command::new("docker");
    isolate_docker(&mut command);
    let settings = command
        .get_envs()
        .find(|(name, _)| *name == "DOCKER_CONFIG")
        .and_then(|(_, value)| value);
    let settings = std::path::Path::new(settings.unwrap());
    assert!(!settings.is_dir());
    assert!(!settings.join("config.json").exists());
}
