use std::collections::HashSet;
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use rayon::{Scope, ThreadPool};

use super::folder::Folder;
use super::listing::{Listed, describe_mount_point, list_folder};
use super::locking::lock;
use crate::model::CancelToken;
use crate::platform::{DirEntryMeta, Kind, Mounts};

const IS_EVERY_MOUNT_NOTED: bool = cfg!(windows);

type Root<Context> = (PathBuf, Context);

pub trait FolderContext: Clone + Send + Sync {
    fn note_unread_part(&self) {}
}

impl FolderContext for () {}

pub struct NextFolders<Context> {
    pub names: Vec<OsString>,
    pub context: Context,
}

pub type FolderChooser<'a, Context> =
    dyn Fn(&Path, &[DirEntryMeta], &Context) -> NextFolders<Context> + Sync + 'a;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Discovery {
    pub unreadable_folders: Vec<PathBuf>,
    pub mounts_left_out: Vec<PathBuf>,
}

pub fn discover<Context: FolderContext>(
    pool: &ThreadPool,
    mounts: &Mounts,
    roots: Vec<Root<Context>>,
    cancel: &CancelToken,
    choose_folders: &FolderChooser<Context>,
) -> Discovery {
    let walk = DiscoveryWalk {
        roots: roots.iter().map(|(root, _)| root.clone()).collect(),
        visited_roots: Mutex::default(),
        mounts,
        cancel,
        choose_folders,
        unreadable_folders: Mutex::default(),
        mounts_left_out: Mutex::default(),
    };
    let mut waiting = roots;
    waiting.sort_by(|(one, _), (other, _)| one.cmp(other));
    while !waiting.is_empty() {
        let (outermost, nested) = split_nested(waiting);
        pool.scope(|scope| {
            for (root, context) in outermost {
                let folder = Folder::start(root, mounts);
                scope.spawn(|scope| walk.visit(folder, context, scope));
            }
        });
        waiting = nested;
        let visited = lock(&walk.visited_roots);
        waiting.retain(|(root, _)| !visited.contains(root));
    }
    let mut mounts_left_out = std::mem::take(&mut *lock(&walk.mounts_left_out));
    mounts_left_out.retain(|mount| !walk.roots.contains(mount));
    mounts_left_out.sort();
    let mut unreadable_folders = std::mem::take(&mut *lock(&walk.unreadable_folders));
    unreadable_folders.sort();
    Discovery {
        unreadable_folders,
        mounts_left_out,
    }
}

fn split_nested<Context>(
    sorted_roots: Vec<Root<Context>>,
) -> (Vec<Root<Context>>, Vec<Root<Context>>) {
    let mut outermost: Vec<Root<Context>> = Vec::new();
    let mut nested = Vec::new();
    for root in sorted_roots {
        let is_nested = outermost
            .last()
            .is_some_and(|(around, _)| root.0.starts_with(around));
        if is_nested {
            nested.push(root);
        } else {
            outermost.push(root);
        }
    }
    (outermost, nested)
}

struct DiscoveryWalk<'a, Context> {
    roots: HashSet<PathBuf>,
    visited_roots: Mutex<HashSet<PathBuf>>,
    mounts: &'a Mounts,
    cancel: &'a CancelToken,
    choose_folders: &'a FolderChooser<'a, Context>,
    unreadable_folders: Mutex<Vec<PathBuf>>,
    mounts_left_out: Mutex<Vec<PathBuf>>,
}

impl<Context: FolderContext> DiscoveryWalk<'_, Context> {
    fn visit<'scope>(&'scope self, folder: Folder, context: Context, scope: &Scope<'scope>)
    where
        Context: 'scope,
    {
        if self.cancel.is_cancelled() {
            return;
        }
        if self.roots.contains(&folder.path) {
            lock(&self.visited_roots).insert(folder.path.clone());
        }
        let Some((listing, is_whole)) = self.list(&folder) else {
            context.note_unread_part();
            return;
        };
        let next = (self.choose_folders)(&folder.path, &listing, &context);
        if !is_whole {
            next.context.note_unread_part();
        }
        let chosen_names: HashSet<OsString> = next.names.into_iter().collect();
        for entry in listing {
            let is_chosen = chosen_names.contains(&entry.name);
            if !entry.meta.was_asked() {
                if is_chosen || IS_EVERY_MOUNT_NOTED {
                    lock(&self.mounts_left_out).push(folder.path.join(&entry.name));
                }
                continue;
            }
            if !is_chosen || entry.meta.kind != Kind::Dir {
                continue;
            }
            let subfolder = folder.subfolder(&entry.name, self.mounts);
            let context = next.context.clone();
            scope.spawn(|scope| self.visit(subfolder, context, scope));
        }
    }

    fn list(&self, folder: &Folder) -> Option<(Vec<DirEntryMeta>, bool)> {
        let mut entries = Vec::new();
        let mut has_unreadable_entry = false;
        let listing = list_folder(folder, self.mounts, &mut |listed| match listed {
            Listed::Entry(entry) => entries.push(entry),
            Listed::MountPoint(name) => {
                entries.push(describe_mount_point(folder, name, self.mounts));
            }
            Listed::Unreadable(_) => has_unreadable_entry = true,
        });
        let is_whole = listing.is_ok() && !has_unreadable_entry;
        if !is_whole {
            lock(&self.unreadable_folders).push(folder.path.clone());
        }
        listing.is_ok().then_some((entries, is_whole))
    }
}
