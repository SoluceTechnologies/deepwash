use std::collections::HashMap;

use super::{describe_power_status, describe_registry_battery};
use crate::metrics::{Battery, BatteryState, Percent};

fn describe(battery: &Battery) -> (Option<f64>, Option<BatteryState>, Option<f64>) {
    let charge = battery.charge.map(Percent::value);
    let capacity_left = battery.capacity_left.map(Percent::value);
    (charge, battery.state, capacity_left)
}

fn read_registry(values: &[(&str, i64)]) -> Result<Option<Battery>, String> {
    let values: HashMap<&str, i64> = values.iter().copied().collect();
    describe_registry_battery(|name| values.get(name).copied())
}

#[test]
fn a_registry_with_percentages_uses_the_raw_capacity() {
    let battery = read_registry(&[
        ("BatteryInstalled", 1),
        ("CurrentCapacity", 80),
        ("MaxCapacity", 100),
        ("AppleRawMaxCapacity", 4_500),
        ("DesignCapacity", 5_000),
        ("IsCharging", 1),
    ]);
    let expected = (Some(80.0), Some(BatteryState::Charging), Some(90.0));
    assert_eq!(describe(&battery.unwrap().unwrap()), expected);
}

#[test]
fn a_registry_with_charges_uses_them() {
    let battery = read_registry(&[
        ("CurrentCapacity", 2_000),
        ("MaxCapacity", 4_000),
        ("DesignCapacity", 5_000),
        ("IsCharging", 0),
        ("ExternalConnected", 0),
    ]);
    let expected = (Some(50.0), Some(BatteryState::Discharging), Some(80.0));
    assert_eq!(describe(&battery.unwrap().unwrap()), expected);
}

#[test]
fn a_percentage_is_never_compared_with_a_charge() {
    let battery = read_registry(&[
        ("CurrentCapacity", 80),
        ("MaxCapacity", 100),
        ("DesignCapacity", 5_000),
        ("FullyCharged", 1),
        ("ExternalConnected", 1),
    ]);
    let expected = (Some(80.0), Some(BatteryState::Full), None);
    assert_eq!(describe(&battery.unwrap().unwrap()), expected);
}

#[test]
fn a_registry_without_a_battery_or_without_numbers_is_told_apart() {
    assert_eq!(read_registry(&[("BatteryInstalled", 0)]), Ok(None));
    assert!(read_registry(&[("BatteryInstalled", 1)]).is_err());
}

#[test]
fn a_power_status_is_understood() {
    let charging = describe_power_status(8, 40, 1).unwrap().unwrap();
    let expected = (Some(40.0), Some(BatteryState::Charging), None);
    assert_eq!(describe(&charging), expected);
    let discharging = describe_power_status(2, 20, 0).unwrap().unwrap();
    assert_eq!(discharging.state, Some(BatteryState::Discharging));
    let full = describe_power_status(1, 100, 1).unwrap().unwrap();
    assert_eq!(full.state, Some(BatteryState::Full));
    let waiting = describe_power_status(1, 80, 1).unwrap().unwrap();
    assert_eq!(waiting.state, Some(BatteryState::NotCharging));
}

#[test]
fn a_power_status_without_a_battery_or_without_numbers_is_told_apart() {
    assert_eq!(describe_power_status(128, 255, 1), Ok(None));
    assert!(describe_power_status(255, 255, 1).is_err());
    assert!(describe_power_status(1, 255, 1).is_err());
}
