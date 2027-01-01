use std::path::Path;

use super::files::{is_asleep, list_sorted, read_line, read_number};
use crate::metrics::{Fan, Missing, Part, Sensors, Temperature};
use crate::platform::temperatures::{keep_plausible, keep_plausible_critical};
use crate::sanitize::clean_text;

const CURRENT_VALUE: &str = "_input";
const MILLIDEGREES: f64 = 1_000.0;

struct Chip<'folder> {
    folder: &'folder Path,
    name: String,
}

pub fn read_sensors(folder: &Path, missing: &mut Vec<Missing>) -> Sensors {
    let mut sensors = Sensors::default();
    for folder in list_sorted(folder).unwrap_or_default() {
        let name = read_line(&folder.join("name"));
        let name = name.unwrap_or_else(|| "unknown".into());
        let chip = Chip {
            folder: &folder,
            name: clean_text(name.as_ref()),
        };
        chip.read(&mut sensors, missing);
    }
    sensors
}

impl Chip<'_> {
    fn read(&self, sensors: &mut Sensors, missing: &mut Vec<Missing>) {
        let (temperatures, fans) = self.list_channels();
        if temperatures.is_empty() && fans.is_empty() {
            return;
        }
        let name = &self.name;
        if is_asleep(&self.folder.join("device")) {
            let why = format!("'{name}' is asleep, and a question would wake it");
            missing.push(Missing::new(Part::Temperatures, why));
            return;
        }
        let found = temperatures
            .iter()
            .filter_map(|channel| self.read_temperature(channel));
        let known_before = sensors.temperatures.len();
        sensors.temperatures.extend(found);
        if sensors.temperatures.len() - known_before < temperatures.len() {
            let why = format!("A sensor of '{name}' gives no usable temperature");
            missing.push(Missing::new(Part::Temperatures, why));
        }
        let found = fans.iter().filter_map(|channel| self.read_fan(channel));
        let known_before = sensors.fans.len();
        sensors.fans.extend(found);
        if sensors.fans.len() - known_before < fans.len() {
            let why = format!("A fan of '{name}' does not give its speed");
            missing.push(Missing::new(Part::Fans, why));
        }
    }

    fn list_channels(&self) -> (Vec<String>, Vec<String>) {
        let files = list_sorted(self.folder).unwrap_or_default();
        let list = |kind: &str| {
            let names = files.iter().filter_map(|file| file.file_name()?.to_str());
            let channels = names.filter_map(|name| name.strip_suffix(CURRENT_VALUE));
            let channels = channels.filter(|channel| channel.starts_with(kind));
            channels.map(str::to_string).collect()
        };
        (list("temp"), list("fan"))
    }

    fn read_temperature(&self, channel: &str) -> Option<Temperature> {
        let read = |value: &str| {
            let file = self.folder.join(format!("{channel}{value}"));
            read_number::<f64>(&file).map(|measured| measured / MILLIDEGREES)
        };
        Some(Temperature {
            celsius: read(CURRENT_VALUE).and_then(keep_plausible)?,
            critical: read("_crit").and_then(keep_plausible_critical),
            name: self.name_channel(channel),
        })
    }

    fn read_fan(&self, channel: &str) -> Option<Fan> {
        let file = self.folder.join(format!("{channel}{CURRENT_VALUE}"));
        Some(Fan {
            turns_per_minute: read_number(&file)?,
            name: self.name_channel(channel),
        })
    }

    fn name_channel(&self, channel: &str) -> String {
        let label = read_line(&self.folder.join(format!("{channel}_label")));
        let label = label.map_or_else(|| channel.into(), |label| clean_text(label.as_ref()));
        format!("{} {label}", self.name)
    }
}
