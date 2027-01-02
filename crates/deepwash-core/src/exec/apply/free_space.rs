use std::collections::HashSet;
use std::path::{Path, PathBuf};

use crate::model::{Item, Target};
use crate::platform::{free_space, metadata};

const ROOT_OF_THE_SYSTEM: &str = "/";

struct Volume {
    folder: PathBuf,
    free_before: Option<u64>,
}

pub struct TouchedVolumes(Vec<Volume>);

impl TouchedVolumes {
    pub fn observe(items: &[&Item]) -> Self {
        let mut seen = HashSet::new();
        let folders = items.iter().filter_map(|item| match &item.target {
            Target::Path { path, identity, .. } if seen.insert(identity.volume) => path.parent(),
            Target::Owner {
                place: Some(place), ..
            } => {
                let volume = metadata(place).ok()?.identity.volume;
                seen.insert(volume).then(|| place.parent()).flatten()
            }
            Target::Owner { place: None, .. } => {
                let root = Path::new(ROOT_OF_THE_SYSTEM);
                let volume = metadata(root).ok()?.identity.volume;
                seen.insert(volume).then_some(root)
            }
            _ => None,
        });
        let observe = |folder: &Path| Volume {
            free_before: free_space(folder).ok(),
            folder: folder.to_path_buf(),
        };
        Self(folders.map(observe).collect())
    }

    pub fn measure_gain(&self) -> Option<i64> {
        let volumes = self.0.iter();
        add_gains(volumes.map(|volume| (volume.free_before, free_space(&volume.folder).ok())))
    }
}

pub fn add_gains(
    volumes: impl ExactSizeIterator<Item = (Option<u64>, Option<u64>)>,
) -> Option<i64> {
    if volumes.len() == 0 {
        return None;
    }
    volumes
        .map(|(before, after)| i64::try_from(after?).ok()?.checked_sub_unsigned(before?))
        .sum()
}
