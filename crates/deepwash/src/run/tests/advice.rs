use deepwash_core::exec::EngineError;
use deepwash_core::providers::docker::EngineKind::{self, Docker, Podman};

use super::fixtures::describe_engine;
use crate::run::EngineSummary;
use crate::run::advice::{
    advise_to_start_any, explain_disk_file, explain_problem, say_all_in_short, say_in_short,
};

fn explain_stopped(engine: &EngineSummary, system: &str) -> String {
    let host = engine.address.clone();
    explain_problem(&EngineError::NotRunning { host }, engine, system)
}

#[test]
fn a_stopped_engine_is_started_in_the_way_of_its_system() {
    let cases: [(EngineKind, &str, &str, &str); 12] = [
        (
            Docker,
            "/var/run/docker.sock",
            "linux",
            "'sudo systemctl start docker'",
        ),
        (
            Docker,
            "/run/user/1000/docker.sock",
            "linux",
            "'systemctl --user start docker'",
        ),
        (
            Docker,
            "/home/a/.docker/desktop/docker.sock",
            "linux",
            "'systemctl --user start docker-desktop'",
        ),
        (
            Podman,
            "/run/user/1000/podman/podman.sock",
            "linux",
            "'systemctl --user start podman.socket'",
        ),
        (
            Podman,
            "/run/podman/podman.sock",
            "linux",
            "'sudo systemctl start podman.socket'",
        ),
        (
            Docker,
            "/home/a/.colima/default/docker.sock",
            "linux",
            "'colima start'",
        ),
        (
            Docker,
            "/Users/a/.colima/default/docker.sock",
            "macos",
            "'colima start'",
        ),
        (
            Docker,
            "/Users/a/.orbstack/run/docker.sock",
            "macos",
            "open OrbStack",
        ),
        (Docker, "/var/run/docker.sock", "macos", "Docker Desktop"),
        (
            Podman,
            "/tmp/podman.sock",
            "macos",
            "'podman machine start'",
        ),
        (
            Docker,
            "//./pipe/docker_engine",
            "windows",
            "open Docker Desktop",
        ),
        (
            Podman,
            "//./pipe/podman-machine-default",
            "windows",
            "'podman machine start'",
        ),
    ];
    for (kind, address, system, expected) in cases {
        let explained = explain_stopped(&describe_engine(kind, address), system);
        assert!(
            explained.contains(expected),
            "{system} {address}: {explained}"
        );
        assert!(explained.contains("never starts an engine"), "{explained}");
    }
}

#[test]
fn an_engine_of_another_computer_gets_no_advice_for_this_one() {
    let engine = EngineSummary {
        is_local: false,
        ..describe_engine(Docker, "tcp://server:2376")
    };
    let explained = explain_stopped(&engine, "linux");
    assert!(explained.contains("another computer"), "{explained}");
    assert!(!explained.contains("systemctl"), "{explained}");
    let host = engine.address.clone();
    let refused = explain_problem(&EngineError::PermissionDenied { host }, &engine, "linux");
    assert!(!refused.contains("sudo"), "{refused}");
    assert_eq!(explain_disk_file(&engine, "windows"), None);
}

#[test]
fn a_disk_file_is_mentioned_only_for_a_virtual_machine() {
    let explain =
        |kind, address, system| explain_disk_file(&describe_engine(kind, address), system);
    assert_eq!(explain(Docker, "/var/run/docker.sock", "linux"), None);
    assert_eq!(explain(Podman, "/run/podman/podman.sock", "linux"), None);
    for (kind, address, system, expected) in [
        (
            Docker,
            "/home/a/.docker/desktop/docker.sock",
            "linux",
            "disk settings",
        ),
        (
            Docker,
            "/home/a/.colima/default/docker.sock",
            "linux",
            "fstrim",
        ),
        (Docker, "/var/run/docker.sock", "macos", "disk settings"),
        (Podman, "/tmp/podman.sock", "macos", "podman machine ssh"),
        (
            Docker,
            "//./pipe/docker_engine",
            "windows",
            "wsl --shutdown",
        ),
    ] {
        let explained = explain(kind, address, system).unwrap();
        assert!(explained.contains("may not shrink"), "{explained}");
        assert!(
            explained.contains(expected),
            "{system} {address}: {explained}"
        );
    }
}

#[test]
fn each_system_has_an_engine_to_start() {
    for (system, expected) in [
        ("linux", "systemctl start docker"),
        ("macos", "Docker Desktop"),
        ("windows", "Docker Desktop"),
    ] {
        assert!(advise_to_start_any(system).contains(expected));
    }
}

#[test]
fn the_advice_to_use_sudo_says_what_it_does_not_read() {
    let engine = describe_engine(Docker, "/var/run/docker.sock");
    let explain = |system| {
        let host = engine.address.clone();
        explain_problem(&EngineError::PermissionDenied { host }, &engine, system)
    };
    let on_linux = explain("linux");
    assert!(on_linux.contains("'sudo deepwash docker'"), "{on_linux}");
    let ages = "--stopped-older-than and --cache-older-than";
    assert!(on_linux.contains(ages), "{on_linux}");
    assert!(on_linux.contains("the settings and contexts of root"));
    let on_macos = explain("macos");
    assert!(on_macos.contains("'sudo deepwash docker'"), "{on_macos}");
    assert!(!on_macos.contains(ages), "{on_macos}");
    assert!(!explain("windows").contains("sudo"));
}

#[test]
fn only_an_engine_that_does_not_run_is_called_so() {
    let host = String::from("unix:///made/up.sock");
    let stopped = say_in_short(&EngineError::NotRunning { host: host.clone() });
    assert_eq!(stopped, "not running");
    let limit = std::time::Duration::from_secs(1);
    let message = String::from("no");
    for other in [
        EngineError::PermissionDenied { host },
        EngineError::TooSlow { limit },
        EngineError::Refused { message },
    ] {
        assert_ne!(say_in_short(&other), stopped);
    }
    assert_eq!(say_all_in_short(&[stopped, stopped]), stopped);
    assert_eq!(
        say_all_in_short(&[stopped, "no permission"]),
        "not available"
    );
    assert_eq!(say_all_in_short(&[]), "not available");
}
