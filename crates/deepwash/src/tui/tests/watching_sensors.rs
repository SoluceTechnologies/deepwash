use deepwash_core::metrics::Temperature;
use ratatui::crossterm::event::KeyCode;

use super::person::Person;
use super::samples::{describe_laptop, see_state};

pub fn sensor(name: &str, celsius: f64, critical: Option<f64>) -> Temperature {
    Temperature {
        name: name.into(),
        celsius,
        critical,
    }
}

pub fn see_sensors(temperatures: Vec<Temperature>) -> Person {
    let mut snapshot = describe_laptop();
    snapshot.sensors.temperatures = temperatures;
    see_state(snapshot)
}

#[test]
fn a_sensor_has_a_name_in_plain_words_and_its_own_in_the_details() {
    for (names, expected) in [
        (&["coretemp Package id 0"][..], "Intel processor"),
        (&["coretemp Core 4"], "Intel processor, core 4"),
        (&["spd5118 temp1"], "memory module"),
        (&["jc42 temp1"], "memory module"),
        (&["amdgpu edge"], "AMD graphics card, edge"),
        (&["nvme Composite"], "NVMe disk"),
        (&["nvme Sensor 2"], "NVMe disk, sensor 2"),
        (&["acpitz temp1"], "thermal zone"),
        (&["k10temp Tdie"], "AMD processor"),
        (&["k10temp Tccd2"], "AMD processor, die 2"),
        (&["k10temp Tctl"], "cooling value of the AMD processor"),
        (&["nct6775 SYSTIN"], "nct6775 SYSTIN"),
        (&["spd5118 temp1", "spd5118 temp1"], "memory module 2"),
        (
            &["nvme Composite", "nvme Composite", "nvme Sensor 1"],
            "NVMe disk 2, sensor 1",
        ),
    ] {
        let temperatures = names.iter().zip(40_u32..);
        let temperatures = temperatures.map(|(name, celsius)| sensor(name, celsius.into(), None));
        let mut person = see_sensors(temperatures.collect());
        person.resize(140, 40);
        let screen = person.look();
        let shown = screen
            .lines()
            .any(|line| line.trim_end().ends_with(expected));
        assert!(shown, "{expected}\n{screen}");
        assert!(screen.contains("its limit is not known"), "{screen}");
        person.press(KeyCode::Right);
        person.press(KeyCode::End);
        let raw = names.last().unwrap();
        assert!(person.look().contains(raw), "{raw}\n{}", person.look());
    }
}

#[test]
fn a_cooling_value_is_the_hottest_only_when_nothing_better_is_known() {
    for better in ["k10temp Tdie", "k10temp Tccd1"] {
        let screen = see_sensors(vec![
            sensor("k10temp Tctl", 90.0, None),
            sensor(better, 63.0, None),
            sensor("nvme Composite", 44.0, None),
        ]);
        let screen = screen.look();
        assert!(screen.contains("63 degrees"), "{screen}");
        assert!(!screen.contains("90 degrees"), "{screen}");
    }
}
