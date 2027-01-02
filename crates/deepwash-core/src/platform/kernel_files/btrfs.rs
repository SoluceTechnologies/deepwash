use std::collections::HashSet;
use std::path::Path;

use super::files::list_sorted;

pub fn find_devices_of_wide_volumes(folder: &Path) -> HashSet<String> {
    let volumes = list_sorted(folder).unwrap_or_default().into_iter();
    let devices = volumes.map(|volume| list_sorted(&volume.join("devices")).unwrap_or_default());
    devices
        .filter(|devices| devices.len() > 1)
        .flatten()
        .filter_map(|device| Some(device.file_name()?.to_string_lossy().into_owned()))
        .collect()
}
