use std::time::SystemTime;

use crate::metrics::{
    Battery, DiskUse, Health, Missing, Part, Percent, RecentLoad, Snapshot, Temperature,
    judge_health,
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
    })
}

fn describe_healthy_computer() -> Snapshot {
    let mut snapshot = Snapshot::start_at(SystemTime::UNIX_EPOCH);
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

#[test]
fn a_healthy_computer_has_100_and_nothing_to_say() {
    let health = judge(|_| ());
    expect_nothing(&health);
    assert_eq!(health.not_checked, []);
}

#[test]
fn a_full_disk_costs_more_the_fuller_it_is() {
    let judge_disk = |total: u64, free: u64| {
        judge(|snapshot| snapshot.disks = vec![disk("/", total * GIGABYTE, free)])
    };
    expect_nothing(&judge_disk(1_000, 100 * GIGABYTE));
    let below_ten = judge_disk(1_000, 100 * GIGABYTE - 1);
    expect(&below_ten, 10, "the disk '/' has 9 % free");
    let at_five = judge_disk(1_000, 50 * GIGABYTE);
    expect(&at_five, 10, "the disk '/' has 5 % free");
    let below_five = judge_disk(1_000, 50 * GIGABYTE - 1);
    expect(&below_five, 25, "the disk '/' has 4 % free");
    let at_one_gigabyte = judge_disk(1_000, GIGABYTE);
    expect(&at_one_gigabyte, 25, "the disk '/' has less than 1 % free");
    let below_one_gigabyte = judge_disk(1_000, 900_000_000);
    expect(&below_one_gigabyte, 40, "the disk '/' has only 900 MB free");
}

#[test]
fn only_the_worst_disk_costs_points() {
    let health = judge(|snapshot| {
        snapshot.disks = vec![
            disk("/", 1_000 * GIGABYTE, 70 * GIGABYTE),
            disk("/data\u{7}", 1_000 * GIGABYTE, 20 * GIGABYTE),
            disk("/work", 1_000 * GIGABYTE, 40 * GIGABYTE),
        ];
    });
    expect(&health, 25, "the disk '/data\u{fffd}' has 2 % free");
}

#[test]
fn a_start_partition_never_counts() {
    let health = judge(|snapshot| {
        let start = disk("/boot/efi", 10 * GIGABYTE - 1, 0);
        snapshot.disks.push(start);
    });
    expect_nothing(&health);
    let health = judge(|snapshot| snapshot.disks.push(disk("/small", 10 * GIGABYTE, 0)));
    expect(&health, 40, "the disk '/small' has only 0 B free");
}

#[test]
fn a_disk_on_a_server_never_counts() {
    let health = judge(|snapshot| {
        let mut server = disk("/server", 1_000 * GIGABYTE, 0);
        server.is_remote = true;
        snapshot.disks.push(server);
    });
    expect_nothing(&health);
    assert_eq!(health.not_checked, []);
}

#[test]
fn little_available_memory_costs_points() {
    let judge_memory =
        |available: u64| judge(|snapshot| snapshot.memory.available = Some(available));
    expect_nothing(&judge_memory(150));
    expect(&judge_memory(149), 10, "14 % of the memory is available");
    expect(&judge_memory(50), 10, "5 % of the memory is available");
    expect(&judge_memory(49), 25, "4 % of the memory is available");
}

#[test]
fn used_swap_costs_points_only_while_memory_is_short() {
    let judge_swap = |available: u64, used: u64| {
        let health = judge(|snapshot| {
            snapshot.memory.available = Some(available);
            snapshot.memory.swap_used = Some(used);
        });
        let mut texts = health.reasons.into_iter().map(|reason| reason.text);
        (health.score, texts.next_back())
    };
    assert_eq!(judge_swap(150, 900), (100, None));
    let memory = Some("14 % of the memory is available".to_string());
    assert_eq!(judge_swap(149, 500), (90, memory));
    let swap = Some("51 % of the swap is used while memory is short".to_string());
    assert_eq!(judge_swap(149, 510), (80, swap));
}

#[test]
fn one_busy_second_costs_nothing() {
    let (busy, calm) = (Some(97.0), Some(20.0));
    expect_nothing(&judge_load(&[calm, busy]));
    expect_nothing(&judge_load(&[calm, busy, busy]));
    expect_nothing(&judge_load(&[busy, busy, Some(90.0)]));
    expect_nothing(&judge_load(&[busy, busy, busy, calm]));
    let health = judge_load(&[calm, busy, Some(91.5), busy]);
    let text = "the processor was at least 91 % busy in the last 3 samples";
    expect(&health, 10, text);
}

#[test]
fn a_gap_in_the_samples_starts_the_count_again() {
    let busy = Some(97.0);
    let health = judge_load(&[busy, busy, None, busy, busy]);
    expect_nothing(&health);
    assert_eq!(health.not_checked, [Part::Processor]);
    let health = judge_load(&[busy, busy, None, busy, busy, busy]);
    assert_eq!(health.score, 90);
}

#[test]
fn a_sensor_above_its_own_limit_costs_points_once() {
    let judge_sensors = |temperatures: Vec<Temperature>| {
        judge(|snapshot| snapshot.sensors.temperatures = temperatures)
    };
    let at_limit = vec![
        sensor("chip", 90.0, Some(90.0)),
        sensor("card", 150.0, None),
    ];
    expect_nothing(&judge_sensors(at_limit));
    let above = vec![
        sensor("chip", 90.5, Some(90.0)),
        sensor("drive\n", 88.0, Some(85.0)),
    ];
    let text = "the sensor 'drive\u{fffd}' is at 88.0 degrees, above its limit of 85.0";
    expect(&judge_sensors(above), 25, text);
}

#[test]
fn a_worn_battery_costs_points() {
    let judge_battery = |left: f64| judge(|snapshot| snapshot.battery = battery(Some(left)));
    expect_nothing(&judge_battery(80.0));
    let worn = "the battery holds 79 % of its first capacity";
    expect(&judge_battery(79.9), 5, worn);
    let more_worn = "the battery holds 60 % of its first capacity";
    expect(&judge_battery(60.0), 5, more_worn);
    let most_worn = "the battery holds 59 % of its first capacity";
    expect(&judge_battery(59.9), 10, most_worn);
}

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
