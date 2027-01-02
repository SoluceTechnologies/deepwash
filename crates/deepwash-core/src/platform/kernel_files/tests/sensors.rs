use std::time::Instant;

use tempfile::tempdir;

use super::write_files;
use crate::metrics::{Missing, Part, Sensors};
use crate::platform::kernel_files::sensors::SensorReader;

fn read(files: &[(&str, &str)]) -> (Sensors, Vec<Missing>) {
    let folder = tempdir().unwrap();
    write_files(folder.path(), files);
    let mut missing = Vec::new();
    let sensors = SensorReader::default().read(folder.path(), Instant::now(), &mut missing);
    (sensors, missing)
}

#[test]
fn temperatures_and_fans_are_read_with_their_names() {
    let (sensors, missing) = read(&[
        ("hwmon0/name", "chip\n"),
        ("hwmon0/temp1_input", "45500\n"),
        ("hwmon0/temp1_label", "Core\n"),
        ("hwmon0/temp1_crit", "100000\n"),
        ("hwmon0/temp2_input", "-5000\n"),
        ("hwmon0/fan1_input", "0\n"),
        ("hwmon0/in0_input", "12\n"),
    ]);
    let temperatures: Vec<_> = sensors
        .temperatures
        .iter()
        .map(|sensor| (sensor.name.as_str(), sensor.celsius, sensor.critical))
        .collect();
    let expected = [("chip Core", 45.5, Some(100.0)), ("chip temp2", -5.0, None)];
    assert_eq!(temperatures, expected);
    assert_eq!(sensors.fans.len(), 1);
    assert_eq!(sensors.fans[0].name, "chip fan1");
    assert_eq!(sensors.fans[0].turns_per_minute, 0);
    assert!(missing.is_empty());
}

#[test]
fn a_value_that_cannot_be_a_temperature_is_left_out() {
    let (sensors, missing) = read(&[
        ("hwmon0/name", "chip\n"),
        ("hwmon0/temp1_input", "-273150\n"),
        ("hwmon0/temp2_input", "40000\n"),
        ("hwmon0/temp2_crit", "65261850\n"),
        ("hwmon0/temp3_input", "40000\n"),
        ("hwmon0/temp3_crit", "0\n"),
    ]);
    let criticals: Vec<_> = sensors
        .temperatures
        .iter()
        .map(|sensor| sensor.critical)
        .collect();
    assert_eq!(criticals, [None, None]);
    assert_eq!(missing.len(), 1);
    assert!(!missing[0].is_failure);
}

#[test]
fn a_chip_that_does_not_answer_is_named_once_and_the_others_stay() {
    let (sensors, missing) = read(&[
        ("hwmon0/name", "silent\n"),
        ("hwmon0/temp1_input", "\n"),
        ("hwmon0/temp2_input", "\n"),
        ("hwmon1/name", "chip\n"),
        ("hwmon1/temp1_input", "30000\n"),
    ]);
    assert_eq!(sensors.temperatures.len(), 1);
    assert_eq!(missing.len(), 1);
    assert_eq!(missing[0].what, Part::Temperatures);
    assert!(missing[0].why.contains("silent"));
    assert!(missing[0].is_failure);
}

#[test]
fn a_chip_with_a_silent_and_an_unconnected_sensor_has_failed() {
    let (_, missing) = read(&[
        ("hwmon0/name", "chip\n"),
        ("hwmon0/temp1_input", "-273200\n"),
        ("hwmon0/temp2_input", "\n"),
    ]);
    let failures: Vec<_> = missing.iter().map(|missing| missing.is_failure).collect();
    assert_eq!(failures, [true]);
}

#[test]
fn a_folder_of_chips_that_cannot_be_listed_has_failed() {
    let folder = tempdir().unwrap();
    write_files(folder.path(), &[("hwmon", "not a folder")]);
    let mut missing = Vec::new();
    let mut reader = SensorReader::default();
    reader.read(&folder.path().join("hwmon"), Instant::now(), &mut missing);
    assert!(missing[0].is_failure);
    missing.clear();
    reader.read(&folder.path().join("nowhere"), Instant::now(), &mut missing);
    assert_eq!(missing, []);
}

#[test]
fn a_sleeping_chip_is_not_woken() {
    let (sensors, missing) = read(&[
        ("hwmon0/name", "card\n"),
        ("hwmon0/temp1_input", "30000\n"),
        ("hwmon0/device/power/runtime_status", "suspended\n"),
    ]);
    assert!(sensors.temperatures.is_empty());
    assert!(missing[0].why.contains("asleep"));
    assert!(!missing[0].is_failure);
}

#[test]
fn a_hard_disk_is_not_kept_from_resting() {
    let (sensors, missing) = read(&[
        ("hwmon0/name", "drivetemp\n"),
        ("hwmon0/temp1_input", "30000\n"),
    ]);
    assert!(sensors.temperatures.is_empty());
    assert_eq!(missing[0].what, Part::Temperatures);
    assert!(missing[0].why.contains("drivetemp"));
    assert!(!missing[0].is_failure);
}

#[test]
fn names_of_sensors_are_cleaned() {
    let (sensors, _) = read(&[
        ("hwmon0/name", "chip\u{1b}[31m\n"),
        ("hwmon0/temp1_input", "30000\n"),
    ]);
    assert_eq!(sensors.temperatures[0].name, "chip\u{fffd}[31m temp1");
}
