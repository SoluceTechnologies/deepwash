mod gaps;
mod rules;

use std::time::SystemTime;

use crate::metrics::{
    Battery, DiskUse, Health, Percent, RecentLoad, Snapshot, Temperature, judge_health,
};

const GIGABYTE: u64 = 1_000_000_000;

fn disk(place: &str, total: u64, free: u64) -> DiskUse {
    DiskUse {
        place: place.into(),
        total: Some(total),
        free: Some(free),
        is_remote: false,
        read: None,
        written: None,
    }
}

fn sensor(name: &str, celsius: f64, critical: Option<f64>) -> Temperature {
    Temperature {
        name: name.into(),
        celsius,
        critical,
    }
}

fn battery(capacity_left: Option<f64>) -> Option<Battery> {
    Some(Battery {
        charge: Percent::new(50.0),
        state: None,
        capacity_left: capacity_left.and_then(Percent::new),
        has_unread_cell: false,
    })
}

fn describe_healthy_computer() -> Snapshot {
    let mut snapshot = Snapshot::start_at(SystemTime::UNIX_EPOCH);
    snapshot.is_complete = true;
    snapshot.disks = vec![disk("/", 1_000 * GIGABYTE, 500 * GIGABYTE)];
    snapshot.memory.total = Some(1_000);
    snapshot.memory.available = Some(600);
    snapshot.memory.swap_total = Some(1_000);
    snapshot.memory.swap_used = Some(100);
    snapshot.sensors.temperatures = vec![sensor("chip", 40.0, Some(100.0))];
    snapshot.battery = battery(Some(95.0));
    snapshot
}

fn note_loads(totals: &[Option<f64>]) -> RecentLoad {
    let mut recent = RecentLoad::default();
    for total in totals {
        let mut snapshot = describe_healthy_computer();
        snapshot.processor.total = total.and_then(Percent::new);
        recent.note(&snapshot);
    }
    recent
}

fn judge(change: impl FnOnce(&mut Snapshot)) -> Health {
    let mut snapshot = describe_healthy_computer();
    change(&mut snapshot);
    judge_health(&snapshot, &note_loads(&[Some(20.0)]))
}

fn judge_load(totals: &[Option<f64>]) -> Health {
    judge_health(&describe_healthy_computer(), &note_loads(totals))
}

fn expect(health: &Health, points: u8, text: &str) {
    assert_eq!(health.score, 100 - points, "{health:?}");
    let reasons = health.reasons.iter();
    let reasons: Vec<_> = reasons
        .map(|reason| (reason.points, &*reason.text))
        .collect();
    assert_eq!(reasons, [(points, text)]);
}

fn expect_nothing(health: &Health) {
    assert_eq!(health.score, 100);
    assert_eq!(health.reasons, []);
}
