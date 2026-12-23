use std::collections::HashSet;
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use rayon::{Scope, ThreadPool};

use super::folder::Folder;
use crate::model::CancelToken;
use crate::platform::{DirEntryMeta, Kind, Mounts, read_dir_meta};

pub struct NextFolders<Context> {
    pub names: Vec<OsString>,
    pub context: Context,
}

pub type FolderChooser<'a, Context> =
    dyn Fn(&Path, &[DirEntryMeta], &Context) -> NextFolders<Context> + Sync + 'a;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Discovery {
    pub unreadable_folders: u64,
}

pub fn discover<Context: Clone + Send + Sync>(
    pool: &ThreadPool,
    mounts: &Mounts,
    roots: Vec<(PathBuf, Context)>,
    cancel: &CancelToken,
    choose_folders: &FolderChooser<Context>,
) -> Discovery {
    let walk = DiscoveryWalk {
        roots: roots.iter().map(|(root, _)| root.clone()).collect(),
        mounts,
        cancel,
        choose_folders,
        unreadable_folders: AtomicU64::new(0),
    };
    let mut started = HashSet::new();
    pool.scope(|scope| {
        for (root, context) in roots {
            if started.insert(root.clone()) {
                let folder = Folder::start(root, mounts);
                scope.spawn(|scope| walk.visit(folder, context, scope));
            }
        }
    });
    Discovery {
        unreadable_folders: walk.unreadable_folders.into_inner(),
    }
}

struct DiscoveryWalk<'a, Context> {
    roots: HashSet<PathBuf>,
    mounts: &'a Mounts,
    cancel: &'a CancelToken,
    choose_folders: &'a FolderChooser<'a, Context>,
    unreadable_folders: AtomicU64,
}

impl<Context: Clone + Send + Sync> DiscoveryWalk<'_, Context> {
    fn visit<'scope>(&'scope self, folder: Folder, context: Context, scope: &Scope<'scope>)
    where
        Context: 'scope,
    {
        if self.cancel.is_cancelled() {
            return;
        }
        let Some(listing) = self.list(&folder) else {
            return;
        };
        let next = (self.choose_folders)(&folder.path, &listing, &context);
        let chosen_names: HashSet<OsString> = next.names.into_iter().collect();
        for entry in listing {
            if entry.meta.kind != Kind::Dir
                || !chosen_names.contains(&entry.name)
                || folder.is_mount_point(&entry.name, self.mounts)
            {
                continue;
            }
            let subfolder = folder.subfolder(&entry.name, self.mounts);
            if !self.roots.contains(subfolder.path.as_path()) {
                let context = next.context.clone();
                scope.spawn(|scope| self.visit(subfolder, context, scope));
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
