use std::collections::HashMap;
use std::time::Instant;

use sysinfo::Networks;

use super::NetworkCounter;
use crate::metrics::{Graphics, Missing, Part};

pub fn read_disk_activity() -> Result<HashMap<String, [u64; 2]>, String> {
    Err("Deepwash cannot read the activity of disks on this system yet".into())
}

pub fn read_network_counters() -> Result<Vec<NetworkCounter>, String> {
    let networks = Networks::new_with_refreshed_list();
    let counters = networks.iter().map(|(name, counts)| NetworkCounter {
        name: name.clone(),
        received: counts.total_received(),
        sent: counts.total_transmitted(),
        is_hardware: false,
    });
    Ok(counters.collect())
}

#[derive(Default)]
pub struct GraphicsReader;

impl GraphicsReader {
    pub fn read(&mut self, _now: Instant, missing: &mut Vec<Missing>) -> Vec<Graphics> {
        let why = "Deepwash cannot read the use of graphics cards on this system yet";
        missing.push(Missing::new(Part::Graphics, why));
        Vec::new()
    }
}

pub fn explain_missing_fans(missing: &mut Vec<Missing>) {
    let why = "Deepwash cannot read the speed of fans on this system yet";
    missing.push(Missing::new(Part::Fans, why));
}
