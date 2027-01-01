use std::collections::HashMap;
use std::fs;
use std::path::Path;
use std::time::Instant;

use crate::metrics::{Battery, Graphics, Missing, Sensors};
use crate::platform::NetworkCounter;
use crate::platform::kernel_files::btrfs::find_devices_of_wide_volumes;
use crate::platform::kernel_files::disk_activity::parse_disk_activity;
use crate::platform::kernel_files::network::parse_network_counters;
use crate::platform::kernel_files::{battery, graphics, sensors};

const DISK_COUNTERS: &str = "/proc/diskstats";
const BTRFS_VOLUMES: &str = "/sys/fs/btrfs";
const NETWORK_COUNTERS: &str = "/proc/net/dev";
const NETWORK_CARDS: &str = "/sys/class/net";
const POWER_SUPPLIES: &str = "/sys/class/power_supply";
const GRAPHICS_CARDS: &str = "/sys/class/drm";
const SENSOR_CHIPS: &str = "/sys/class/hwmon";

pub fn read_disk_activity() -> Result<HashMap<String, [u64; 2]>, String> {
    let mut activity = parse_disk_activity(&read_text(DISK_COUNTERS)?);
    let shared = find_devices_of_wide_volumes(Path::new(BTRFS_VOLUMES));
    activity.retain(|device, _| !shared.contains(device));
    Ok(activity)
}

pub fn read_network_counters() -> Result<Vec<NetworkCounter>, String> {
    let has_hardware = |name: &str| Path::new(NETWORK_CARDS).join(name).join("device").exists();
    let text = read_text(NETWORK_COUNTERS)?;
    Ok(parse_network_counters(&text, has_hardware))
}

fn read_text(file: &str) -> Result<String, String> {
    let text = fs::read(file).map_err(|error| format!("{file} cannot be read: {error}"))?;
    Ok(String::from_utf8_lossy(&text).into_owned())
}

pub fn read_battery(missing: &mut Vec<Missing>) -> Option<Battery> {
    battery::read_battery(Path::new(POWER_SUPPLIES), missing)
}

#[derive(Default)]
pub struct GraphicsReader(graphics::GraphicsReader);

impl GraphicsReader {
    pub fn read(&mut self, now: Instant, missing: &mut Vec<Missing>) -> Vec<Graphics> {
        self.0.read(Path::new(GRAPHICS_CARDS), now, missing)
    }
}

#[derive(Default)]
pub struct SensorReader(sensors::SensorReader);

impl SensorReader {
    pub fn read(&mut self, now: Instant, missing: &mut Vec<Missing>) -> Sensors {
        self.0.read(Path::new(SENSOR_CHIPS), now, missing)
    }
}
