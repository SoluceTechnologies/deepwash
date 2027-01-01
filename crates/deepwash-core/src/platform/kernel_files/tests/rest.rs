use std::path::Path;
use std::time::{Duration, Instant};

use tempfile::tempdir;

use super::write_files;
use crate::metrics::Percent;
use crate::platform::kernel_files::graphics::GraphicsReader;
use crate::platform::kernel_files::rest::Rest;
use crate::platform::kernel_files::sensors::SensorReader;

const POWER_CONTROL: &str = "card0/device/power/control";
const POWER_STATUS: &str = "card0/device/power/runtime_status";

fn read_busy(reader: &mut GraphicsReader, folder: &Path, now: Instant, busy: &str) -> Option<f64> {
    write_files(folder, &[("card0/device/gpu_busy_percent", busy)]);
    let cards = reader.read(folder, now, &mut Vec::new());
    cards[0].busy.map(Percent::value)
}

fn read_temperature(reader: &mut SensorReader, folder: &Path, now: Instant, text: &str) -> f64 {
    write_files(folder, &[("hwmon0/temp1_input", text)]);
    let sensors = reader.read(folder, now, &mut Vec::new());
    sensors.temperatures[0].celsius
}

fn after(start: Instant, seconds: u64) -> Instant {
    start + Duration::from_secs(seconds)
}

#[test]
fn a_card_that_may_rest_is_asked_every_15_s_only() {
    let folder = tempdir().unwrap();
    let folder = folder.path();
    write_files(
        folder,
        &[(POWER_CONTROL, "auto\n"), (POWER_STATUS, "active\n")],
    );
    let mut reader = GraphicsReader::default();
    let start = Instant::now();
    assert_eq!(read_busy(&mut reader, folder, start, "10"), Some(10.0));
    let soon = after(start, 14);
    assert_eq!(read_busy(&mut reader, folder, soon, "20"), Some(10.0));
    let later = after(start, 15);
    assert_eq!(read_busy(&mut reader, folder, later, "30"), Some(30.0));

    write_files(folder, &[(POWER_STATUS, "suspended\n")]);
    let asleep = after(start, 30);
    assert_eq!(read_busy(&mut reader, folder, asleep, "40"), None);
    write_files(folder, &[(POWER_STATUS, "active\n")]);
    let awake = after(start, 31);
    assert_eq!(read_busy(&mut reader, folder, awake, "50"), Some(50.0));
}

#[test]
fn a_card_that_never_rests_is_asked_each_time() {
    for (control, status) in [("on\n", "active\n"), ("auto\n", "unsupported\n")] {
        let folder = tempdir().unwrap();
        let folder = folder.path();
        write_files(folder, &[(POWER_CONTROL, control), (POWER_STATUS, status)]);
        let mut reader = GraphicsReader::default();
        let start = Instant::now();
        assert_eq!(read_busy(&mut reader, folder, start, "10"), Some(10.0));
        let soon = after(start, 1);
        assert_eq!(read_busy(&mut reader, folder, soon, "20"), Some(20.0));
    }
}

#[test]
fn a_chip_is_asked_every_5_s_and_every_15_s_when_it_may_rest() {
    for (control, seconds) in [("on\n", 5), ("auto\n", 15)] {
        let folder = tempdir().unwrap();
        let folder = folder.path();
        write_files(
            folder,
            &[
                ("hwmon0/name", "chip\n"),
                ("hwmon0/device/power/control", control),
                ("hwmon0/device/power/runtime_status", "active\n"),
            ],
        );
        let mut reader = SensorReader::default();
        let start = Instant::now();
        assert_eq!(read_temperature(&mut reader, folder, start, "10000"), 10.0);
        let soon = after(start, seconds - 1);
        assert_eq!(read_temperature(&mut reader, folder, soon, "20000"), 10.0);
        let later = after(start, seconds);
        assert_eq!(read_temperature(&mut reader, folder, later, "30000"), 30.0);
    }
}

#[test]
fn a_device_without_power_files_never_rests() {
    let folder = tempdir().unwrap();
    assert_eq!(Rest::of(folder.path()), Rest::Never);
}
