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
    kept: Keeper<Vec<Temperature>>,
}

impl SensorReader {
    pub fn read(&mut self, now: Instant, missing: &mut Vec<Missing>) -> Sensors {
        let components = &mut self.components;
        let temperatures = self.kept.read(Path::new("all"), now, || {
            components.refresh(true);
            (list_temperatures(components), LIFETIME)
        });
        if temperatures.is_empty() {
            let why = "No sensor gives a temperature";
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
