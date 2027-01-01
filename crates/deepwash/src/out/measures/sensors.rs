use deepwash_core::metrics::{
    Battery, BatteryState, Part, Percent, Snapshot, Temperature, write_apart, write_share,
};

use super::{Measure, Reading};
use crate::out::sensor_names::{
    is_cooling_value, is_measured_inside_an_amd_processor, name_sensors,
};
use crate::out::words::write_count;

const LIMIT_NOT_KNOWN: &str = "its limit is not known";

pub fn describe_sensors(snapshot: &Snapshot) -> Vec<Measure> {
    let sensors = &snapshot.sensors;
    let hottest = describe_hottest(&sensors.temperatures);
    let turns = sensors.fans.iter().map(|fan| fan.turns_per_minute).max();
    let fans = turns.map(|turns| {
        let count = sensors.fans.len();
        let others = (count > 1).then(|| format!("the fastest of {count}"));
        let turns = Reading::Value(format!("{} a minute", write_count(turns, "turn")));
        let label = if count > 1 { "Fans" } else { "Fan" };
        Measure::new(Part::Fans, label, turns).with_facts([others])
    });
    hottest.into_iter().chain(fans).collect()
}

fn describe_hottest(temperatures: &[Temperature]) -> Option<Measure> {
    let names = name_sensors(temperatures);
    let place = find_hottest(temperatures)?;
    let (sensor, name) = (temperatures.get(place)?, names.get(place)?);
    let (degrees, limit) = say_degrees(sensor);
    let hottest = Measure::new(Part::Temperatures, "Hottest", Reading::Value(degrees));
    Some(hottest.with_facts([Some(name.clone()), Some(limit)]))
}

fn find_hottest(temperatures: &[Temperature]) -> Option<usize> {
    let excess = |sensor: &Temperature| Some(sensor.celsius - sensor.critical?);
    let numbered = || temperatures.iter().enumerate();
    let above = numbered().filter_map(|(place, sensor)| {
        let excess = excess(sensor).filter(|excess| *excess > 0.0)?;
        Some((place, excess))
    });
    let above = above.max_by(|(_, one), (_, other)| one.total_cmp(other));
    let mut sensors = temperatures.iter();
    let has_a_better_one = sensors.any(|sensor| is_measured_inside_an_amd_processor(&sensor.name));
    let hottest = numbered()
        .filter(|(_, sensor)| !(has_a_better_one && is_cooling_value(&sensor.name)))
        .max_by(|(_, one), (_, other)| one.celsius.total_cmp(&other.celsius));
    above
        .map(|(place, _)| place)
        .or(hottest.map(|(place, _)| place))
}

pub fn say_degrees(sensor: &Temperature) -> (String, String) {
    match sensor.critical {
        Some(limit) => {
            let (celsius, limit) = write_apart(sensor.celsius, limit);
            (
                format!("{celsius} degrees"),
                format!("its limit is {limit} degrees"),
            )
        }
        None => (
            format!("{:.0} degrees", sensor.celsius),
            LIMIT_NOT_KNOWN.into(),
        ),
    }
}

pub fn describe_battery(battery: &Battery) -> Measure {
    let reading = battery.charge.map_or(Reading::NotAvailable, Reading::Share);
    let state = battery.state.map(|state| name_state(state).to_string());
    let left = battery.capacity_left.map(Percent::value).map(write_share);
    let left = left.map(|left| format!("{left} of its first capacity"));
    Measure::new(Part::Battery, "Battery", reading).with_facts([state, left])
}

fn name_state(state: BatteryState) -> &'static str {
    match state {
        BatteryState::Charging => "charging",
        BatteryState::Discharging => "discharging",
        BatteryState::Full => "full",
        BatteryState::NotCharging => "not charging",
    }
}
