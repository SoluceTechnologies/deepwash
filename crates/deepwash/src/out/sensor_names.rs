use std::collections::HashMap;

use deepwash_core::metrics::{Part, Penalty, Temperature};
use deepwash_core::sanitize::clean_text;

const COOLING_VALUE: &str = "cooling value of the AMD processor";
const AMD_PROCESSOR: &str = "k10temp";

struct PlainName {
    device: &'static str,
    place: String,
}

impl PlainName {
    fn new(device: &'static str, place: impl Into<String>) -> Self {
        Self {
            device,
            place: place.into(),
        }
    }

    fn find(raw_name: &str) -> Option<Self> {
        let (chip, label) = raw_name.split_once(' ')?;
        match chip {
            AMD_PROCESSOR if is_cooling_value(raw_name) => Some(Self::new(COOLING_VALUE, "")),
            AMD_PROCESSOR if label == "Tdie" => Some(Self::new("AMD processor", "")),
            AMD_PROCESSOR => {
                let die = label.strip_prefix("Tccd")?;
                Some(Self::new("AMD processor", format!("die {die}")))
            }
            "coretemp" if label.starts_with("Package id ") => {
                Some(Self::new("Intel processor", ""))
            }
            "coretemp" => {
                let core = label.strip_prefix("Core ")?;
                Some(Self::new("Intel processor", format!("core {core}")))
            }
            "spd5118" | "jc42" => Some(Self::new("memory module", "")),
            "amdgpu" if label.starts_with("temp") => Some(Self::new("AMD graphics card", "")),
            "amdgpu" => Some(Self::new("AMD graphics card", label)),
            "nvme" if label == "Composite" => Some(Self::new("NVMe disk", "")),
            "nvme" => {
                let sensor = label.strip_prefix("Sensor ")?;
                Some(Self::new("NVMe disk", format!("sensor {sensor}")))
            }
            "acpitz" => Some(Self::new("thermal zone", "")),
            _ => None,
        }
    }

    fn write(&self, number: Option<usize>) -> String {
        let number = number.map_or(String::new(), |number| format!(" {number}"));
        let place = if self.place.is_empty() {
            String::new()
        } else {
            format!(", {}", self.place)
        };
        format!("{}{number}{place}", self.device)
    }
}

pub fn is_cooling_value(raw_name: &str) -> bool {
    let label = raw_name.strip_prefix(AMD_PROCESSOR).map(str::trim_start);
    label.is_some_and(|label| ["Tctl", "temp1"].contains(&label))
}

pub fn is_measured_inside_an_amd_processor(raw_name: &str) -> bool {
    let label = raw_name.strip_prefix(AMD_PROCESSOR).map(str::trim_start);
    label.is_some_and(|label| label == "Tdie" || label.starts_with("Tccd"))
}

pub fn write_reason(reason: &Penalty, sensors: &[Temperature]) -> String {
    let Some(subject) = &reason.subject else {
        return reason.text.clone();
    };
    let mut places = sensors.iter();
    let place = places.position(|sensor| clean_text(sensor.name.as_ref()) == *subject);
    let name = place.and_then(|place| name_sensors(sensors).into_iter().nth(place));
    match name.filter(|_| reason.part == Part::Temperatures) {
        Some(name) => replace_subject(reason, &name),
        None => reason.text.clone(),
    }
}

pub fn replace_subject(reason: &Penalty, name: &str) -> String {
    let subject = reason.subject.as_deref().unwrap_or_default();
    let (raw, plain) = (format!("'{subject}'"), format!("'{name}'"));
    reason.text.replacen(&raw, &plain, 1)
}

pub fn name_sensors(sensors: &[Temperature]) -> Vec<String> {
    let raw_names = sensors.iter();
    let raw_names: Vec<String> = raw_names
        .map(|sensor| clean_text(sensor.name.as_ref()))
        .collect();
    let plain_names = raw_names.iter().map(|name| PlainName::find(name));
    let plain_names: Vec<Option<PlainName>> = plain_names.collect();
    let numbers = number_devices(&plain_names);
    let names = raw_names.into_iter().zip(&plain_names).zip(numbers);
    names
        .map(|((raw_name, plain), number)| match plain {
            Some(plain) => plain.write(number),
            None => raw_name,
        })
        .collect()
}

fn number_devices(names: &[Option<PlainName>]) -> Vec<Option<usize>> {
    let mut found: HashMap<&str, Device> = HashMap::new();
    let numbers = names.iter().map(|name| {
        let name = name.as_ref()?;
        let device = found.entry(name.device).or_default();
        if device.count == 0 || device.places.contains(&name.place.as_str()) {
            device.count += 1;
            device.places.clear();
        }
        device.places.push(&name.place);
        Some((name.device, device.count))
    });
    let numbers: Vec<Option<(&str, usize)>> = numbers.collect();
    let is_one_of_many = |device: &str| found.get(device).is_some_and(|device| device.count > 1);
    numbers
        .into_iter()
        .map(|number| {
            let (device, number) = number?;
            is_one_of_many(device).then_some(number)
        })
        .collect()
}

#[derive(Default)]
struct Device<'names> {
    count: usize,
    places: Vec<&'names str>,
}
