use tempfile::tempdir;

use super::write_files;
use crate::metrics::{Battery, BatteryState, Missing, Part, Percent};
use crate::platform::kernel_files::battery::read_battery;

const HALF_FULL: &str = "\
POWER_SUPPLY_NAME=BAT0
POWER_SUPPLY_TYPE=Battery
POWER_SUPPLY_STATUS=Discharging
POWER_SUPPLY_PRESENT=1
POWER_SUPPLY_ENERGY_FULL_DESIGN=80000000
POWER_SUPPLY_ENERGY_FULL=60000000
POWER_SUPPLY_ENERGY_NOW=30000000
POWER_SUPPLY_CAPACITY=50
";

fn read(files: &[(&str, &str)]) -> (Option<Battery>, Vec<Missing>) {
    let folder = tempdir().unwrap();
    write_files(folder.path(), files);
    let mut missing = Vec::new();
    (read_battery(folder.path(), &mut missing), missing)
}

fn describe(battery: &Battery) -> (Option<f64>, Option<BatteryState>, Option<f64>) {
    let charge = battery.charge.map(Percent::value);
    let capacity_left = battery.capacity_left.map(Percent::value);
    (charge, battery.state, capacity_left)
}

#[test]
fn a_battery_tells_its_charge_and_what_it_still_holds() {
    let (battery, missing) = read(&[("BAT0/type", "Battery\n"), ("BAT0/uevent", HALF_FULL)]);
    let expected = (Some(50.0), Some(BatteryState::Discharging), Some(75.0));
    assert_eq!(describe(&battery.unwrap()), expected);
    assert!(missing.is_empty());
}

#[test]
fn a_missing_battery_is_none_and_not_listed_as_missing() {
    let mut missing = Vec::new();
    let nowhere = tempdir().unwrap().path().join("power_supply");
    assert_eq!(read_battery(&nowhere, &mut missing), None);
    assert!(missing.is_empty());

    let empty_bay = "POWER_SUPPLY_TYPE=Battery\nPOWER_SUPPLY_PRESENT=0\n";
    let (battery, missing) = read(&[
        ("AC/type", "Mains\n"),
        ("AC/uevent", "POWER_SUPPLY_ONLINE=1\n"),
        ("BAT1/type", "Battery\n"),
        ("BAT1/uevent", empty_bay),
    ]);
    assert_eq!(battery, None);
    assert!(missing.is_empty());
}

#[test]
fn the_battery_of_a_mouse_is_left_out() {
    let mouse = "POWER_SUPPLY_SCOPE=Device\nPOWER_SUPPLY_CAPACITY=5\n";
    let (battery, missing) = read(&[("mouse/type", "Battery\n"), ("mouse/uevent", mouse)]);
    assert_eq!(battery, None);
    assert!(missing.is_empty());
}

#[test]
fn the_description_of_a_sleeping_mouse_is_never_opened() {
    let (battery, missing) = read(&[("mouse/type", "Battery\n"), ("mouse/scope", "Device\n")]);
    assert_eq!(battery, None);
    assert!(missing.is_empty(), "{missing:?}");
}

#[test]
fn a_battery_that_cannot_be_read_is_listed_as_missing() {
    let without_numbers = "POWER_SUPPLY_TYPE=Battery\nPOWER_SUPPLY_CAPACITY=unknown\n";
    for files in [
        vec![("BAT0/type", "Battery\n")],
        vec![("BAT0/type", "Battery\n"), ("BAT0/uevent", without_numbers)],
    ] {
        let (battery, missing) = read(&files);
        assert_eq!(battery, None);
        assert_eq!(missing.len(), 1);
        assert_eq!(missing[0].what, Part::Battery);
        assert!(missing[0].why.contains("BAT0"));
    }
}

#[test]
fn a_broken_line_loses_one_value_only() {
    let broken = HALF_FULL.replace("ENERGY_FULL_DESIGN=80000000", "ENERGY_FULL_DESIGN=8oooo");
    let (battery, _) = read(&[("BAT0/type", "Battery\n"), ("BAT0/uevent", &broken)]);
    let expected = (Some(50.0), Some(BatteryState::Discharging), None);
    assert_eq!(describe(&battery.unwrap()), expected);
}

#[test]
fn two_batteries_are_added_up_by_what_they_hold() {
    let small_and_full = "\
POWER_SUPPLY_STATUS=Full
POWER_SUPPLY_ENERGY_FULL_DESIGN=20000000
POWER_SUPPLY_ENERGY_FULL=20000000
POWER_SUPPLY_ENERGY_NOW=20000000
";
    let (battery, _) = read(&[
        ("BAT0/type", "Battery\n"),
        ("BAT0/uevent", HALF_FULL),
        ("BAT1/type", "Battery\n"),
        ("BAT1/uevent", small_and_full),
    ]);
    let expected = (Some(62.5), Some(BatteryState::Discharging), Some(80.0));
    assert_eq!(describe(&battery.unwrap()), expected);
}

#[test]
fn a_cell_that_cannot_be_read_leaves_a_mark() {
    let (battery, missing) = read(&[
        ("BAT0/type", "Battery\n"),
        ("BAT0/uevent", HALF_FULL),
        ("BAT1/type", "Battery\n"),
    ]);
    assert!(battery.unwrap().has_unread_cell);
    assert_eq!(missing.len(), 1);
    let (battery, _) = read(&[("BAT0/type", "Battery\n"), ("BAT0/uevent", HALF_FULL)]);
    assert!(!battery.unwrap().has_unread_cell);
}

#[test]
fn a_battery_that_gives_only_a_percentage_is_shown() {
    let simple = "POWER_SUPPLY_STATUS=Unknown\nPOWER_SUPPLY_CAPACITY=42\n";
    let (battery, _) = read(&[("BAT0/type", "Battery\n"), ("BAT0/uevent", simple)]);
    assert_eq!(describe(&battery.unwrap()), (Some(42.0), None, None));
}
