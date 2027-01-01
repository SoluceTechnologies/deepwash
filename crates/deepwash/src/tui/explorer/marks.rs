use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use deepwash_core::model::{Item, Size, add_sizes};
use deepwash_core::providers::analyze::{Marked, plan_removal};
use deepwash_core::scan::FolderEntry;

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
        } else if let Some(mark) = describe_mark(&path, entry) {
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
            if path.parent() != Some(&listing.folder) || listing.problem.is_some() {
                return true;
            }
            let entry = listing.find_path(path);
            let entry = entry.and_then(|position| listing.entries.get(position));
            let latest = entry.and_then(|entry| describe_mark(path, entry));
            let is_kept = latest.is_some_and(|latest| is_unchanged(mark, &latest));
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

pub fn describe_mark(path: &Path, entry: &FolderEntry) -> Option<Marked> {
    Some(Marked {
        path: path.to_path_buf(),
        shown: entry.shown.clone()?,
        size: entry.size,
        newest: entry.newest,
    })
}

pub fn is_unchanged(mark: &Marked, latest: &Marked) -> bool {
    let read = |mark: &Marked| {
        let shown = &mark.shown;
        (shown.identity, shown.len, shown.modified)
    };
    read(mark) == read(latest) && (mark.size, mark.newest) == (latest.size, latest.newest)
}
