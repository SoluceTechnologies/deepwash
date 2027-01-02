use std::time::Instant;

use crate::metrics::{Missing, Part, Sensors};
use crate::platform::without_kernel_files::explain_missing_fans;

#[derive(Default)]
pub struct SensorReader;

impl SensorReader {
    pub fn read(&mut self, _now: Instant, missing: &mut Vec<Missing>) -> Sensors {
        let why = "Windows gives temperatures to administrators only, through a slow service";
        missing.push(Missing::new(Part::Temperatures, why));
        explain_missing_fans(missing);
        Sensors::default()
    }
}

pub fn read_load() -> Option<[f64; 3]> {
    None
}
