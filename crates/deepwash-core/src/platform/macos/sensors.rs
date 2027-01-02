use std::path::Path;
use std::time::{Duration, Instant};

use sysinfo::Components;

use crate::metrics::{Missing, Part, Sensors, Temperature};
use crate::platform::keeper::Keeper;
use crate::platform::temperatures::{keep_plausible, keep_plausible_critical};
use crate::platform::without_kernel_files::explain_missing_fans;
use crate::sanitize::clean_text;

const LIFETIME: Duration = Duration::from_secs(5);

#[derive(Default)]
pub struct SensorReader {
    components: Components,
    kept: Keeper<(Vec<Temperature>, usize)>,
}

impl SensorReader {
    pub fn read(&mut self, now: Instant, missing: &mut Vec<Missing>) -> Sensors {
        let components = &mut self.components;
        let (temperatures, silent_count) = self.kept.read(Path::new("all"), now, || {
            components.refresh(true);
            let silent = components
                .iter()
                .filter(|sensor| sensor.temperature().is_none());
            let silent_count = silent.count();
            ((list_temperatures(components), silent_count), LIFETIME)
        });
        if temperatures.is_empty() {
            let why = "No sensor gives a temperature";
            missing.push(Missing::new(Part::Temperatures, why));
        }
        if silent_count > 0 {
            let why = format!("Sensors that do not answer: {silent_count}");
            missing.push(Missing::new(Part::Temperatures, why));
        }
        explain_missing_fans(missing);
        Sensors {
            temperatures,
            fans: Vec::new(),
        }
    }
}

fn list_temperatures(components: &Components) -> Vec<Temperature> {
    let read = |value: Option<f32>| value.map(f64::from);
    let temperatures = components.iter().filter_map(|component| {
        Some(Temperature {
            name: clean_text(component.label().as_ref()),
            celsius: read(component.temperature()).and_then(keep_plausible)?,
            critical: read(component.critical()).and_then(keep_plausible_critical),
        })
    });
    temperatures.collect()
}
