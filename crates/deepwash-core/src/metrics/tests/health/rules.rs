use super::{GIGABYTE, battery, disk, expect, expect_nothing, judge, judge_load, sensor};
use crate::metrics::{Part, Temperature};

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
    let just_below_one_gigabyte = judge_disk(1_000, GIGABYTE - 1);
    let text = "the disk '/' has only 1 GB free";
    expect(&just_below_one_gigabyte, 40, text);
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
    let text = "the sensor 'drive\u{fffd}' is at 88 degrees, above its limit of 85";
    expect(&judge_sensors(above), 25, text);
}

#[test]
fn a_temperature_and_its_limit_are_never_written_alike() {
    for (celsius, limit, text) in [
        (100.04, 100.0, "100.04 degrees, above its limit of 100.00"),
        (90.3, 90.0, "90.3 degrees, above its limit of 90.0"),
        (90.6, 90.0, "91 degrees, above its limit of 90"),
    ] {
        let health = judge(|snapshot| {
            snapshot.sensors.temperatures = vec![sensor("chip", celsius, Some(limit))];
        });
        expect(&health, 25, &format!("the sensor 'chip' is at {text}"));
    }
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
fn a_reason_names_the_disk_or_the_sensor_that_costs_the_points() {
    let health = judge(|snapshot| {
        let full = disk("/data\u{7}", 1_000 * GIGABYTE, 20 * GIGABYTE);
        snapshot.disks.push(full);
        snapshot.memory.available = Some(149);
        snapshot.sensors.temperatures = vec![sensor("drive\n", 88.0, Some(85.0))];
    });
    let reasons = health.reasons.into_iter();
    let named: Vec<_> = reasons
        .map(|reason| (reason.part, reason.subject))
        .collect();
    let expected = [
        (Part::Disks, Some("/data\u{fffd}".to_string())),
        (Part::Temperatures, Some("drive\u{fffd}".to_string())),
        (Part::Memory, None),
    ];
    assert_eq!(named, expected);
}
