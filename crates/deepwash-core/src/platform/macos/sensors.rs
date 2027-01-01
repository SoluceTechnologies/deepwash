use sysinfo::Components;

use crate::metrics::{Missing, Part, Sensors, Temperature};
use crate::platform::temperatures::{keep_plausible, keep_plausible_critical};
use crate::platform::without_kernel_files::explain_missing_fans;
use crate::sanitize::clean_text;

#[derive(Default)]
pub struct SensorReader {
    components: Components,
}

impl SensorReader {
    pub fn read(&mut self, missing: &mut Vec<Missing>) -> Sensors {
        self.components.refresh(true);
        let temperatures = self.components.iter().filter_map(|component| {
            Some(Temperature {
                name: clean_text(component.label().as_ref()),
                celsius: component
                    .temperature()
                    .map(f64::from)
                    .and_then(keep_plausible)?,
                critical: component
                    .critical()
                    .map(f64::from)
                    .and_then(keep_plausible_critical),
            })
        });
        let temperatures: Vec<Temperature> = temperatures.collect();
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
