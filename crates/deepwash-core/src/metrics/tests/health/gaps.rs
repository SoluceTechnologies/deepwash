use std::time::SystemTime;

use super::{
    GIGABYTE, battery, describe_healthy_computer, disk, expect_nothing, judge, note_loads, sensor,
};
use crate::metrics::{Health, Missing, Part, RecentLoad, Snapshot, judge_health};

#[test]
fn what_is_not_known_costs_nothing_and_is_named() {
    let empty = Snapshot::start_at(SystemTime::UNIX_EPOCH);
    let health = judge_health(&empty, &RecentLoad::default());
    expect_nothing(&health);
    let expected = [
        Part::Disks,
        Part::Memory,
        Part::Swap,
        Part::Processor,
        Part::Temperatures,
    ];
    assert_eq!(health.not_checked, expected);

    let health = judge(|snapshot| {
        let mut silent = disk("/silent", 0, 0);
        (silent.total, silent.free) = (None, None);
        snapshot.disks.push(silent);
        snapshot.battery = battery(None);
    });
    expect_nothing(&health);
    assert_eq!(health.not_checked, [Part::Disks, Part::Battery]);

    let health = judge(|snapshot| {
        snapshot.battery = None;
        let missing = Missing::new(Part::Battery, "it cannot be read");
        snapshot.missing.push(missing);
    });
    assert_eq!(health.not_checked, [Part::Battery]);
}

#[test]
fn unknown_swap_is_named_only_when_it_could_matter() {
    let health = judge(|snapshot| snapshot.memory.swap_used = None);
    assert_eq!(health.not_checked, []);
    let health = judge(|snapshot| {
        snapshot.memory.available = Some(100);
        snapshot.memory.swap_used = None;
    });
    assert_eq!(health.score, 90);
    assert_eq!(health.not_checked, [Part::Swap]);
}

#[test]
fn a_computer_without_swap_was_checked() {
    let health = judge(|snapshot| {
        snapshot.memory.available = Some(100);
        snapshot.memory.swap_total = Some(0);
        snapshot.memory.swap_used = Some(0);
    });
    assert_eq!(health.score, 90);
    assert_eq!(health.not_checked, []);
}

fn judge_the_worst_computer() -> Health {
    let mut snapshot = describe_healthy_computer();
    snapshot.disks = vec![disk("/", 100 * GIGABYTE, 0)];
    snapshot.memory.available = Some(0);
    snapshot.memory.swap_used = Some(1_000);
    snapshot.sensors.temperatures = vec![sensor("chip", 120.0, Some(90.0))];
    snapshot.battery = battery(Some(10.0));
    judge_health(&snapshot, &note_loads(&[Some(100.0); 3]))
}

#[test]
fn the_score_never_leaves_0_to_100() {
    let health = judge_the_worst_computer();
    assert_eq!(health.score, 0);
    let points = health.reasons.iter().map(|reason| u32::from(reason.points));
    assert_eq!(points.sum::<u32>(), 120);
}

#[test]
fn the_heaviest_reason_is_first() {
    let health = judge_the_worst_computer();
    let points: Vec<_> = health.reasons.iter().map(|reason| reason.points).collect();
    assert_eq!(points, [40, 25, 25, 10, 10, 10]);
}
