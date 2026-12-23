use std::collections::HashSet;
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use rayon::{Scope, ThreadPool};

use super::folder::Folder;
use crate::model::CancelToken;
use crate::platform::{DirEntryMeta, Kind, Mounts, read_dir_meta};

pub type FolderChooser<'a> = dyn Fn(&Path, &[DirEntryMeta]) -> Vec<OsString> + Sync + 'a;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Discovery {
    pub unreadable_folders: u64,
}

pub fn discover(
    pool: &ThreadPool,
    mounts: &Mounts,
    roots: &[PathBuf],
    cancel: &CancelToken,
    choose_folders: &FolderChooser,
) -> Discovery {
    let walk = DiscoveryWalk {
        roots: roots.iter().map(PathBuf::as_path).collect(),
        mounts,
        cancel,
        choose_folders,
        unreadable_folders: AtomicU64::new(0),
    };
    pool.scope(|scope| {
        for root in &walk.roots {
            let folder = Folder::start(root.to_path_buf(), mounts);
            scope.spawn(|scope| walk.visit(folder, scope));
        }
    });
    Discovery {
        unreadable_folders: walk.unreadable_folders.into_inner(),
    }
}

struct DiscoveryWalk<'a> {
    roots: HashSet<&'a Path>,
    mounts: &'a Mounts,
    cancel: &'a CancelToken,
    choose_folders: &'a FolderChooser<'a>,
    unreadable_folders: AtomicU64,
}

impl DiscoveryWalk<'_> {
    fn visit<'scope>(&'scope self, folder: Folder, scope: &Scope<'scope>) {
        if self.cancel.is_cancelled() {
            return;
        }
        let Some(listing) = self.list(&folder) else {
            return;
        };
        let chosen_names: HashSet<OsString> = (self.choose_folders)(&folder.path, &listing)
            .into_iter()
            .collect();
        for entry in listing {
            if entry.meta.kind != Kind::Dir
                || !chosen_names.contains(&entry.name)
                || folder.is_mount_point(&entry.name, self.mounts)
            {
                continue;
            }
            let subfolder = folder.subfolder(&entry.name, self.mounts);
            if !self.roots.contains(subfolder.path.as_path()) {
                scope.spawn(|scope| self.visit(subfolder, scope));
            }
        }
    }

    fn list(&self, folder: &Folder) -> Option<Vec<DirEntryMeta>> {
        let mut entries = Vec::new();
        let mut has_unreadable_entry = false;
        let listing = read_dir_meta(&folder.path, &mut |entry| match entry {
            Ok(entry) => entries.push(entry),
            Err(_) => has_unreadable_entry = true,
        });
        if listing.is_err() || has_unreadable_entry {
            self.unreadable_folders.fetch_add(1, Ordering::Relaxed);
        }
        listing.is_ok().then_some(entries)
    }
}
