use std::path::{Path, PathBuf};

use super::disks::{DiskList, DiskMount};

pub struct Volume {
    pub name: String,
    pub places: Option<Vec<PathBuf>>,
}

impl Volume {
    #[cfg(windows)]
    pub fn unread() -> Self {
        Self {
            name: String::new(),
            places: None,
        }
    }
}

pub fn choose_lettered_disks(
    volumes: Vec<Volume>,
    letters: Vec<PathBuf>,
    is_remote: impl Fn(&Path) -> Option<bool>,
) -> DiskList {
    let is_whole = volumes.iter().all(|volume| volume.places.is_some());
    let describe = |place: PathBuf, disk: &str| {
        Some(DiskMount {
            is_remote: is_remote(&place)?,
            place,
            disk: disk.into(),
        })
    };
    let mut disks = Vec::new();
    for Volume { name, places } in volumes {
        let places = places.into_iter().flatten();
        disks.extend(places.filter_map(|place| describe(place, &name)));
    }
    for letter in letters {
        let belongs_to_a_volume = disks.iter().any(|disk| disk.place == letter);
        let name = letter.to_string_lossy().into_owned();
        let disk = describe(letter, &name).filter(|disk| disk.is_remote || !is_whole);
        disks.extend(disk.filter(|_| !belongs_to_a_volume));
    }
    DiskList { disks, is_whole }
}

#[cfg(test)]
mod tests;
