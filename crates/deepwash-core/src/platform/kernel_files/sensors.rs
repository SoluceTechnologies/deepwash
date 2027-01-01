use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use super::files::{list_if_present, read_line, read_number};
use super::rest::Rest;
use crate::metrics::{Fan, Missing, Part, Sensors, Temperature};
use crate::platform::keeper::Keeper;
use crate::platform::temperatures::{keep_plausible, keep_plausible_critical};
use crate::sanitize::clean_text;

const CURRENT_VALUE: &str = "_input";
const KEEPS_A_HARD_DISK_AWAKE: &str = "drivetemp";
const LIFETIME: Duration = Duration::from_secs(5);
const MILLIDEGREES: f64 = 1_000.0;

enum Silence {
    Unreadable,
    Impossible,
}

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
        let chips = list_if_present(folder).unwrap_or_else(|error| {
            let why = format!("The list of sensors cannot be read: {error}");
            missing.push(Missing::new(Part::Temperatures, why));
            Vec::new()
        });
        for folder in chips {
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
        let name = &self.name;
        let files = list_if_present(self.folder).unwrap_or_else(|error| {
            let why = format!("The sensors of '{name}' cannot be listed: {error}");
            missing.push(Missing::new(Part::Temperatures, why));
            Vec::new()
        });
        let temperatures = list_channels(&files, "temp");
        let fans = list_channels(&files, "fan");
        if temperatures.is_empty() && fans.is_empty() {
            return;
        }
        if let Some(why) = self.find_reason_to_leave_alone(rest) {
            missing.push(Missing::without_failure(Part::Temperatures, why));
            return;
        }
        let mut is_unreadable = false;
        let mut is_impossible = false;
        for channel in temperatures {
            match self.read_temperature(&channel) {
                Ok(temperature) => sensors.temperatures.push(temperature),
                Err(Silence::Unreadable) => is_unreadable = true,
                Err(Silence::Impossible) => is_impossible = true,
            }
        }
        if is_unreadable {
            let why = format!("A sensor of '{name}' does not answer");
            missing.push(Missing::new(Part::Temperatures, why));
        } else if is_impossible {
            let why = format!("A sensor of '{name}' gives a value that is no temperature");
            missing.push(Missing::without_failure(Part::Temperatures, why));
        }
        let found = fans.iter().filter_map(|channel| self.read_fan(channel));
        sensors.fans.extend(found);
        if sensors.fans.len() < fans.len() {
            let why = format!("A fan of '{name}' does not give its speed");
            missing.push(Missing::new(Part::Fans, why));
        }
    }

    fn find_reason_to_leave_alone(&self, rest: Rest) -> Option<String> {
        let name = &self.name;
        if rest == Rest::Asleep {
            return Some(format!("'{name}' is asleep, and a question would wake it"));
        }
        (name == KEEPS_A_HARD_DISK_AWAKE)
            .then(|| format!("'{name}' is not asked, because this can keep a hard disk awake"))
    }

    fn read_temperature(&self, channel: &str) -> Result<Temperature, Silence> {
        let read = |value: &str| {
            let file = self.folder.join(format!("{channel}{value}"));
            read_number::<f64>(&file).map(|measured| measured / MILLIDEGREES)
        };
        let celsius = read(CURRENT_VALUE).ok_or(Silence::Unreadable)?;
        Ok(Temperature {
            celsius: keep_plausible(celsius).ok_or(Silence::Impossible)?,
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

fn list_channels(files: &[PathBuf], kind: &str) -> Vec<String> {
    let names = files.iter().filter_map(|file| file.file_name()?.to_str());
    let channels = names.filter_map(|name| name.strip_suffix(CURRENT_VALUE));
    let channels = channels.filter(|channel| channel.starts_with(kind));
    channels.map(str::to_string).collect()
}
