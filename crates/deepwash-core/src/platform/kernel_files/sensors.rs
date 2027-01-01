use std::path::Path;
use std::time::{Duration, Instant};

use super::files::{list_sorted, read_line, read_number};
use super::rest::Rest;
use crate::metrics::{Fan, Missing, Part, Sensors, Temperature};
use crate::platform::keeper::Keeper;
use crate::platform::temperatures::{keep_plausible, keep_plausible_critical};
use crate::sanitize::clean_text;

const CURRENT_VALUE: &str = "_input";
const KEEPS_A_HARD_DISK_AWAKE: &str = "drivetemp";
const LIFETIME: Duration = Duration::from_secs(5);
const MILLIDEGREES: f64 = 1_000.0;

struct Chip<'folder> {
    folder: &'folder Path,
    name: String,
}

#[derive(Default)]
pub struct SensorReader {
    kept: Keeper<(Sensors, Vec<Missing>)>,
}

impl SensorReader {
    pub fn read(&mut self, folder: &Path, now: Instant, missing: &mut Vec<Missing>) -> Sensors {
        let mut all = Sensors::default();
        for folder in list_sorted(folder).unwrap_or_default() {
            let (sensors, reasons) = self.kept.read(&folder, now, || read_chip(&folder));
            all.temperatures.extend(sensors.temperatures);
            all.fans.extend(sensors.fans);
            missing.extend(reasons);
        }
        all
    }
}

fn read_chip(folder: &Path) -> ((Sensors, Vec<Missing>), Duration) {
    let name = read_line(&folder.join("name"));
    let name = name.unwrap_or_else(|| "unknown".into());
    let chip = Chip {
        folder,
        name: clean_text(name.as_ref()),
    };
    let rest = Rest::of(&folder.join("device"));
    let mut sensors = Sensors::default();
    let mut missing = Vec::new();
    chip.read(rest, &mut sensors, &mut missing);
    ((sensors, missing), rest.choose_lifetime(LIFETIME))
}

impl Chip<'_> {
    fn read(&self, rest: Rest, sensors: &mut Sensors, missing: &mut Vec<Missing>) {
        let (temperatures, fans) = self.list_channels();
        if temperatures.is_empty() && fans.is_empty() {
            return;
        }
        let name = &self.name;
        let mut explain = |part: Part, why: String| missing.push(Missing::new(part, why));
        if rest == Rest::Asleep {
            let why = format!("'{name}' is asleep, and a question would wake it");
            return explain(Part::Temperatures, why);
        }
        if name == KEEPS_A_HARD_DISK_AWAKE {
            let why = format!("'{name}' is not asked, because this can keep a hard disk awake");
            return explain(Part::Temperatures, why);
        }
        let found = temperatures.iter();
        let found = found.filter_map(|channel| self.read_temperature(channel));
        sensors.temperatures.extend(found);
        if sensors.temperatures.len() < temperatures.len() {
            let why = format!("A sensor of '{name}' gives no usable temperature");
            explain(Part::Temperatures, why);
        }
        let found = fans.iter().filter_map(|channel| self.read_fan(channel));
        sensors.fans.extend(found);
        if sensors.fans.len() < fans.len() {
            let why = format!("A fan of '{name}' does not give its speed");
            explain(Part::Fans, why);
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
