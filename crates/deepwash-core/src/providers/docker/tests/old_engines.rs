use std::ffi::OsStr;
use std::time::Duration;

use serde_json::{Value, json};

use super::fake_engine::FakeEngine;
use super::fixtures::{at_second, connect, find_endpoint, name_local_host, read_snapshot};
use crate::exec::{ProbeError, Program};
use crate::model::{CancelToken, Size};
use crate::providers::docker::snapshot::list_program_arguments;
use crate::providers::docker::{CacheInfo, InUse, Snapshot};
use crate::units::read_human_size;

const REPORT: &str = include_str!("../../../../tests/fixtures/docker/program_report.json");

type Answer = Result<Vec<u8>, ProbeError>;

fn give_report(_: &[&OsStr], _: Duration, _: &CancelToken) -> Answer {
    Ok(REPORT.into())
}

fn give_part_of_the_report(_: &[&OsStr], _: Duration, _: &CancelToken) -> Answer {
    Ok(REPORT.as_bytes()[..REPORT.len() / 2].into())
}

fn give_report_without_cache(_: &[&OsStr], _: Duration, _: &CancelToken) -> Answer {
    Ok(b"{\"Volumes\":[]}".into())
}

fn give_report_with_an_unreadable_last_use(_: &[&OsStr], _: Duration, _: &CancelToken) -> Answer {
    let changed = REPORT.replace("2024-03-01 10:20:30.5 +0000 UTC", "3 days ago");
    assert_ne!(changed, REPORT);
    Ok(changed.into())
}

fn check_question(arguments: &[&OsStr], _: Duration, _: &CancelToken) -> Answer {
    assert_eq!(arguments[0], "--host");
    assert!(arguments[1].to_str().unwrap().contains("://"));
    Ok(REPORT.into())
}

fn stop_like_a_cancelled_program(_: &[&OsStr], _: Duration, _: &CancelToken) -> Answer {
    Err(ProbeError::Cancelled {
        program: Program::Docker,
    })
}

fn describe_volumes() -> Value {
    let volumes = ["data", "logs", "remote", "new"].map(|name| {
        json!({
            "Name": name, "Driver": "local", "Mountpoint": "/made/up", "Labels": null,
            "Scope": "local", "Options": null
        })
    });
    json!({ "Volumes": volumes })
}

fn read_through_program(
    ask_program: fn(&[&OsStr], Duration, &CancelToken) -> Answer,
) -> Result<Snapshot, crate::exec::EngineError> {
    let server = FakeEngine::start("1.43");
    server.answer("/volumes", describe_volumes());
    let mut engine = connect(&server).unwrap();
    engine.ask_program = ask_program;
    engine.snapshot(&CancelToken::new())
}

#[test]
fn old_disk_usage_shape_is_read() {
    let snapshot = read_through_program(give_report).unwrap();
    let sizes: Vec<Size> = snapshot.volumes.iter().map(|volume| volume.size).collect();
    assert_eq!(
        sizes,
        [
            Size::Estimated(1_093_000_000),
            Size::Estimated(0),
            Size::Unknown,
            Size::Unknown
        ]
    );
    let in_use = snapshot.volumes.iter().map(|volume| volume.in_use);
    let expected = [InUse::Yes, InUse::No, InUse::No, InUse::No];
    assert!(in_use.eq(expected));
    let last_used = at_second(1_709_288_430) + Duration::from_nanos(500_000_000);
    assert_eq!(
        snapshot.cache.unwrap(),
        [
            CacheInfo {
                id: "cache1".into(),
                size: Size::Estimated(12_300),
                in_use: false,
                shared: false,
                last_used: Some(last_used),
                created: Some(at_second(1_704_067_200)),
            },
            CacheInfo {
                id: "cache2".into(),
                size: Size::Estimated(45_600_000),
                in_use: true,
                shared: true,
                last_used: None,
                created: Some(at_second(1_704_063_600)),
            }
        ]
    );
}

#[test]
fn without_the_docker_program_the_values_are_not_available() {
    let server = FakeEngine::start("1.43");
    server.answer("/volumes", describe_volumes());
    let snapshot = read_snapshot(&server).unwrap();
    assert_eq!(snapshot.cache, None);
    assert!(
        snapshot
            .volumes
            .iter()
            .all(|volume| volume.size == Size::Unknown)
    );
    assert_eq!(snapshot.notes.len(), 1);
    assert!(snapshot.notes[0].contains("docker was not found"));
}

#[test]
fn a_damaged_report_of_the_program_is_not_available() {
    for ask_program in [give_part_of_the_report, give_report_without_cache] {
        let snapshot = read_through_program(ask_program).unwrap();
        assert_eq!(snapshot.cache, None);
        assert_eq!(snapshot.notes.len(), 1);
    }
}

#[test]
fn a_cancelled_program_cancels_the_snapshot() {
    let error = read_through_program(stop_like_a_cancelled_program).unwrap_err();
    assert_eq!(error, crate::exec::EngineError::Cancelled);
}

#[test]
fn the_program_is_asked_only_below_version_1_52() {
    let server = FakeEngine::start("1.52");
    read_snapshot(&server).unwrap();
    let asked = |server: &FakeEngine| {
        let requests = server.list_requests();
        requests.iter().any(|path| path.contains("/system/df"))
    };
    assert!(asked(&server));
    let server = FakeEngine::start("1.51");
    let mut engine = connect(&server).unwrap();
    engine.ask_program = check_question;
    assert!(
        engine
            .snapshot(&CancelToken::new())
            .unwrap()
            .cache
            .is_some()
    );
    assert!(!asked(&server));
}

#[test]
fn the_program_is_always_told_which_engine_to_ask() {
    for host in [
        name_local_host("engine").as_str(),
        "tcp://prod.example:2375",
    ] {
        let arguments = list_program_arguments(&find_endpoint(host)).unwrap();
        assert_eq!(arguments[..2], ["--host", host]);
        assert_eq!(
            arguments[2..],
            ["system", "df", "--verbose", "--format", "{{json .}}"]
        );
    }
    assert_eq!(
        list_program_arguments(&find_endpoint("ssh://build.example")),
        None
    );
}

#[test]
fn sizes_written_for_people_are_estimates() {
    for (written, expected) in [
        ("0B", Size::Estimated(0)),
        ("999B", Size::Estimated(999)),
        ("12.3kB", Size::Estimated(12_300)),
        ("1.093GB", Size::Estimated(1_093_000_000)),
        ("2TB", Size::Estimated(2_000_000_000_000)),
        ("N/A", Size::Unknown),
        ("-1B", Size::Unknown),
        ("", Size::Unknown),
        ("GB", Size::Unknown),
        ("NaNB", Size::Unknown),
        ("infGB", Size::Unknown),
        ("12 parsecs", Size::Unknown),
    ] {
        assert_eq!(read_human_size(written), expected, "{written}");
    }
}

#[test]
fn a_last_use_that_the_program_writes_differently_makes_the_cache_unavailable() {
    let snapshot = read_through_program(give_report_with_an_unreadable_last_use).unwrap();
    assert_eq!(snapshot.cache, None);
    assert_eq!(snapshot.notes.len(), 1);
    assert_eq!(snapshot.volumes[0].size, Size::Estimated(1_093_000_000));
}
