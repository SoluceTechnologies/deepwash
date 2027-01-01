use std::cmp::Reverse;
use std::ffi::OsStr;
use std::path::{Path, PathBuf};

use deepwash_core::model::Size;
use deepwash_core::sanitize::clean_text;
use deepwash_core::scan::{FolderEntry, OpenedFolder};

use super::Order;

#[derive(Debug)]
pub struct Listing {
    pub folder: PathBuf,
    pub size: Size,
    pub files: u64,
    pub entries: Vec<FolderEntry>,
    pub problem: Option<String>,
    pub largest: Size,
    searched_names: Vec<String>,
    by_size: Vec<usize>,
    by_age: Vec<usize>,
    by_name: Vec<usize>,
}

impl Default for Listing {
    fn default() -> Self {
        Self::build(PathBuf::new(), Size::Exact(0), 0, Vec::new())
    }
}

impl From<OpenedFolder> for Listing {
    fn from(opened: OpenedFolder) -> Self {
        let facts = opened.facts;
        Self {
            problem: opened.problem,
            ..Self::build(opened.path, facts.size, facts.files, opened.entries)
        }
    }
}

impl Listing {
    pub fn build(folder: PathBuf, size: Size, files: u64, entries: Vec<FolderEntry>) -> Self {
        let names = entries.iter().map(|entry| clean_text(&entry.name));
        let searched_names: Vec<String> = names.map(|name| name.to_lowercase()).collect();
        let mut by_name: Vec<usize> = (0..entries.len()).collect();
        by_name.sort_unstable_by_key(|position| {
            (&*searched_names[*position], &*entries[*position].name)
        });
        let mut by_size = by_name.clone();
        by_size.sort_by_key(|position| {
            let size = entries[*position].size;
            (size == Size::Unknown, Reverse(size.known_bytes()))
        });
        let mut by_age = by_name.clone();
        by_age.sort_by_key(|position| {
            let newest = entries[*position].newest;
            (newest.is_none(), newest)
        });
        let largest = by_size.first().map(|position| entries[*position].size);
        Self {
            folder,
            size,
            files,
            problem: None,
            largest: largest.unwrap_or(Size::Exact(0)),
            entries,
            searched_names,
            by_size,
            by_age,
            by_name,
        }
    }

    pub fn locate(&self, entry: &FolderEntry) -> PathBuf {
        self.folder.join(&entry.name)
    }

    pub fn list_in(&self, order: Order) -> &[usize] {
        match order {
            Order::Biggest => &self.by_size,
            Order::Oldest => &self.by_age,
            Order::Name => &self.by_name,
        }
    }

    pub fn is_matched(&self, position: usize, wanted: &str) -> bool {
        let name = self.searched_names.get(position);
        wanted.is_empty() || name.is_some_and(|name| name.contains(wanted))
    }

    pub fn find(&self, name: &OsStr) -> Option<usize> {
        let wanted = (&*clean_text(name).to_lowercase(), name);
        let place = self.by_name.binary_search_by(|position| {
            let name = &*self.searched_names[*position];
            (name, &*self.entries[*position].name).cmp(&wanted)
        });
        place.ok().map(|place| self.by_name[place])
    }

    pub fn find_path(&self, path: &Path) -> Option<usize> {
        let inside = path.strip_prefix(&self.folder).ok()?;
        self.find(inside.as_os_str())
    }
}
