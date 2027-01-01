use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use deepwash_core::model::{Item, Size, add_sizes};
use deepwash_core::providers::analyze::{Marked, plan_removal};
use deepwash_core::scan::{EntryKind, FolderEntry, FolderState};

use super::{Listing, name_folder};

#[derive(Debug)]
pub struct Marks {
    pub total: Size,
    by_path: BTreeMap<PathBuf, Marked>,
}

impl Default for Marks {
    fn default() -> Self {
        Self {
            total: Size::Exact(0),
            by_path: BTreeMap::new(),
        }
    }
}

impl Marks {
    pub fn count(&self) -> usize {
        self.by_path.len()
    }

    pub fn holds(&self, path: &Path, entry: &FolderEntry) -> bool {
        let mark = self.by_path.get(path);
        let shown = entry.shown.as_ref();
        mark.zip(shown)
            .is_some_and(|(mark, shown)| mark.shown.identity == shown.identity)
    }

    pub fn is_marked(&self, path: &Path) -> bool {
        self.by_path.contains_key(path)
    }

    pub fn list(&self) -> Vec<Marked> {
        self.by_path.values().cloned().collect()
    }

    pub fn find_around<'path>(&self, path: &'path Path) -> Option<&'path Path> {
        let mut above = path.ancestors().skip(1);
        above.find(|folder| self.is_marked(folder))
    }

    pub fn iterate_paths(&self) -> impl Iterator<Item = &Path> {
        self.by_path.keys().map(PathBuf::as_path)
    }

    pub fn toggle(&mut self, root: &Path, path: PathBuf, entry: &FolderEntry) {
        if self.holds(&path, entry) {
            self.by_path.remove(&path);
        } else if let Ok(mark) = Marked::describe(&path, entry) {
            self.by_path.insert(path, mark);
        }
        self.add_up(root);
    }

    pub fn replace(&mut self, root: &Path, marked: Vec<Marked>) -> Vec<String> {
        let marked = marked.into_iter().map(|mark| (mark.path.clone(), mark));
        let marked: BTreeMap<PathBuf, Marked> = marked.collect();
        let earlier = std::mem::replace(&mut self.by_path, marked);
        let gone = earlier
            .keys()
            .filter(|path| !self.by_path.contains_key(*path));
        let gone = gone.map(|path| name_folder(path)).collect();
        self.add_up(root);
        gone
    }

    pub fn clear(&mut self) -> usize {
        std::mem::take(self).count()
    }

    pub fn refresh(&mut self, root: &Path, listing: &Listing) -> Vec<String> {
        let mut dropped = Vec::new();
        self.by_path.retain(|path, mark| {
            let is_kept = listing.problem.is_some() || may_stay(mark, listing);
            if !is_kept {
                dropped.push(name_folder(path));
            }
            is_kept
        });
        self.add_up(root);
        dropped
    }

    fn add_up(&mut self, root: &Path) {
        let plan = plan_removal(root, &self.list());
        let items: Vec<&Item> = plan.items.iter().collect();
        self.total = add_sizes(&items);
    }
}

fn may_stay(mark: &Marked, listing: &Listing) -> bool {
    let Ok(inside) = mark.path.strip_prefix(&listing.folder) else {
        return true;
    };
    let mut names = inside.components();
    let Some(first) = names.next() else {
        return true;
    };
    let entry = listing.find(first.as_os_str());
    let Some(entry) = entry.and_then(|position| listing.entries.get(position)) else {
        return false;
    };
    if names.next().is_some() {
        return matches!(
            entry.kind,
            EntryKind::Folder(FolderState::Read | FolderState::PartlyRead)
        );
    }
    let latest = Marked::describe(&mark.path, entry);
    latest.is_ok_and(|latest| mark.is_unchanged(&latest))
}
