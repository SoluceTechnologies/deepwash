use std::path::Path;

use crate::platform::{DirEntryMeta, Kind, metadata};

const SMALLEST_LARGE_FILE: u64 = 1_000_000;
const PACKAGE_STORE: [&str; 2] = ["node_modules", ".pnpm"];

pub struct LinkCountReader<'a> {
    folder: &'a Path,
    is_in_package_store: bool,
}

impl<'a> LinkCountReader<'a> {
    pub fn for_folder(folder: &'a Path) -> Self {
        Self {
            folder,
            is_in_package_store: is_in_package_store(folder),
        }
    }

    pub fn find(&self, entry: &DirEntryMeta) -> Option<u64> {
        entry.meta.links.or_else(|| self.read_when_worth_it(entry))
    }

    fn read_when_worth_it(&self, entry: &DirEntryMeta) -> Option<u64> {
        let is_worth_it = entry.meta.kind == Kind::File
            && (self.is_in_package_store || entry.meta.len >= SMALLEST_LARGE_FILE);
        if !is_worth_it {
            return None;
        }
        metadata(&self.folder.join(&entry.name)).ok()?.links
    }
}

fn is_in_package_store(folder: &Path) -> bool {
    let names = || folder.iter();
    names()
        .zip(names().skip(1))
        .any(|(parent, child)| [parent, child] == PACKAGE_STORE)
}
