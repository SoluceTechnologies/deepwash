use std::collections::{BTreeMap, HashMap};
use std::path::Path;

use crate::model::{Item, Target};

pub(super) struct Exclusions<'run> {
    targets: &'run BTreeMap<String, Target>,
    id_at: HashMap<&'run Path, &'run str>,
    id_inside: HashMap<&'run Path, &'run str>,
}

impl<'run> Exclusions<'run> {
    pub(super) fn read(targets: &'run BTreeMap<String, Target>) -> Self {
        let mut id_at = HashMap::new();
        let mut id_inside = HashMap::new();
        for (id, target) in targets {
            let Some(path) = target.find_path() else {
                continue;
            };
            id_at.entry(path).or_insert(id.as_str());
            for folder in path.ancestors().skip(1) {
                id_inside.entry(folder).or_insert(id.as_str());
            }
        }
        Self {
            targets,
            id_at,
            id_inside,
        }
    }

    pub(super) fn name(&self, item: &Item) -> bool {
        self.targets.contains_key(&item.id)
    }

    pub(super) fn cover(&self, item: &Item) -> bool {
        self.name(item) || self.find_folder_around(item).is_some()
    }

    pub(super) fn keep(&self, item: &Item) -> bool {
        if self.targets.is_empty() {
            return false;
        }
        self.cover(item)
            || self.find_folder_inside(item).is_some()
            || self.find_folder_changed_too(item).is_some()
    }

    pub(super) fn find_folder_around(&self, item: &Item) -> Option<&'run str> {
        if self.name(item) {
            return None;
        }
        self.find_around(item.find_path()?)
    }

    pub(super) fn find_folder_inside(&self, item: &Item) -> Option<&'run str> {
        self.find_inside(item.find_path()?)
    }

    pub(super) fn find_folder_changed_too(&self, item: &Item) -> Option<&'run str> {
        let mut folders = item.target.list_folders_changed_too();
        folders.find_map(|folder| {
            self.find_around(folder)
                .or_else(|| self.find_inside(folder))
        })
    }

    fn find_around(&self, folder: &Path) -> Option<&'run str> {
        let mut folders = folder.ancestors();
        folders.find_map(|folder| self.id_at.get(folder).copied())
    }

    fn find_inside(&self, folder: &Path) -> Option<&'run str> {
        self.id_inside.get(folder).copied()
    }
}
