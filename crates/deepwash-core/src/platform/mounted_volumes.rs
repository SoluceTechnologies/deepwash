use std::path::{Path, PathBuf};

use super::disks::{DiskMount, mark_disks_behind_servers};

const DEVICES: &str = "/dev";

pub struct MountedVolume {
    pub place: PathBuf,
    pub source: PathBuf,
    pub is_remote: bool,
    pub is_read_only: bool,
    pub is_hidden_from_people: bool,
    pub is_mounted_when_needed: bool,
}

pub fn choose_disks(volumes: &[MountedVolume]) -> Vec<DiskMount> {
    let mut disks: Vec<DiskMount> = volumes
        .iter()
        .filter(|volume| volume.is_a_disk_for_people())
        .map(|volume| DiskMount {
            place: volume.place.clone(),
            disk: volume.source.to_string_lossy().into_owned(),
            is_remote: volume.is_remote,
        })
        .collect();
    let servers: Vec<PathBuf> = volumes
        .iter()
        .filter(|volume| volume.is_remote && !volume.is_mounted_when_needed)
        .map(|volume| volume.place.clone())
        .collect();
    mark_disks_behind_servers(&mut disks, &servers);
    disks
}

impl MountedVolume {
    fn is_a_disk_for_people(&self) -> bool {
        let is_root = self.place == Path::new("/");
        let is_usual_disk = !self.is_read_only && self.source.starts_with(DEVICES);
        let is_listed = self.is_remote || is_root || is_usual_disk;
        is_listed && !self.is_hidden_from_people && !self.is_mounted_when_needed
    }
}

#[cfg(test)]
mod tests;
