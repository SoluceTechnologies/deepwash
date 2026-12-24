use std::collections::HashMap;
use std::path::Path;

use crate::model::{Item, Target};

pub(super) struct Exclusions<'run> {
    targets: &'run HashMap<String, Target>,
    id_at: HashMap<&'run Path, &'run str>,
}

impl<'run> Exclusions<'run> {
    pub(super) fn read(targets: &'run HashMap<String, Target>) -> Self {
        let places = targets
            .iter()
            .filter_map(|(id, target)| Some((target.find_path()?, id.as_str())));
        Self {
            targets,
            id_at: places.collect(),
        }
    }

    pub(super) fn name(&self, item: &Item) -> bool {
        self.targets.contains_key(&item.id)
    }

    pub(super) fn cover(&self, item: &Item) -> bool {
        self.name(item) || self.find_folder_around(item).is_some()
    }

    pub(super) fn find_folder_around(&self, item: &Item) -> Option<&'run str> {
        if self.name(item) {
            return None;
        }
        let mut folders = item.find_path()?.ancestors();
        folders.find_map(|folder| self.id_at.get(folder).copied())
    }
}
