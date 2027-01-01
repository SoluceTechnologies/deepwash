use std::ffi::OsStr;
use std::sync::{Mutex, MutexGuard};
use std::time::{Duration, SystemTime};

use rayon::{Scope, ThreadPool};

use super::biggest::{BigFile, BiggestFiles};
use super::listing::{Listed, list_folder};
use super::node::{FolderId, FolderState, Note, OwnTotals};
use super::tree::Tree;
use crate::model::CancelToken;
use crate::platform::{DirEntryMeta, Kind, Mounts, metadata};
use crate::scan::folder::Folder;
use crate::scan::link_count::LinkCountReader;
use crate::scan::linked_files::{LinkedFile, LinkedFiles};
use crate::scan::locking::lock;
use crate::scan::totals::may_have_other_names;

const A_YEAR: Duration = Duration::from_secs(365 * 24 * 60 * 60);

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Explored {
    pub largest: Vec<BigFile>,
    pub oldest: Vec<BigFile>,
    pub entries: u64,
    pub is_complete: bool,
}

#[derive(Default)]
struct Finds {
    largest: BiggestFiles,
    largest_unchanged_for_a_year: BiggestFiles,
    entries: u64,
}

pub fn explore(pool: &ThreadPool, mounts: &Mounts, tree: &Tree, cancel: &CancelToken) -> Explored {
    let walk = ExploreWalk {
        mounts,
        tree,
        cancel,
        a_year_ago: SystemTime::now().checked_sub(A_YEAR),
        linked_files: LinkedFiles::new(),
        finds_by_thread: (0..pool.current_num_threads())
            .map(|_| Mutex::default())
            .collect(),
    };
    let root = Folder::start(tree.find_path(tree.root()), mounts);
    walk.count_root(&root);
    pool.scope(|scope| walk.visit(&root, tree.root(), scope));
    walk.conclude()
}

struct ExploreWalk<'a> {
    mounts: &'a Mounts,
    tree: &'a Tree,
    cancel: &'a CancelToken,
    a_year_ago: Option<SystemTime>,
    linked_files: LinkedFiles,
    finds_by_thread: Vec<Mutex<Finds>>,
}

impl ExploreWalk<'_> {
    fn count_root(&self, root: &Folder) {
        let allocated = metadata(&root.path).ok().and_then(|meta| meta.allocated);
        let totals = OwnTotals {
            bytes: self.know_or_note(allocated, self.tree.root()),
            ..OwnTotals::default()
        };
        self.tree.add_upwards(self.tree.root(), &totals);
    }

    fn visit<'scope>(&'scope self, folder: &Folder, id: FolderId, scope: &Scope<'scope>) {
        if self.cancel.is_cancelled() {
            self.tree.note(id, Note::SomethingIsMissing);
        } else {
            let totals = self.count_entries(folder, id, scope);
            self.tree.add_upwards(id, &totals);
        }
        self.tree.finish_own_entries(id);
    }

    fn count_entries<'scope>(
        &'scope self,
        folder: &Folder,
        id: FolderId,
        scope: &Scope<'scope>,
    ) -> OwnTotals {
        let link_counts = LinkCountReader::for_folder(&folder.path);
        let mut totals = OwnTotals::default();
        let mut finds = self.lock_own_finds();
        let mut is_empty = true;
        let listing = list_folder(folder, self.mounts, &mut |listed| {
            is_empty = false;
            match listed {
                Listed::Unreadable => self.tree.note(id, Note::SomethingIsMissing),
                Listed::MountPoint(name) => self.add_mount_point(folder, id, &name),
                Listed::Entry(entry) if entry.meta.kind == Kind::Dir => {
                    finds.entries += 1;
                    let bytes = self.enter(folder, id, &entry, scope);
                    totals.bytes = totals.bytes.saturating_add(bytes);
                }
                Listed::Entry(entry) => {
                    finds.entries += 1;
                    let link_count = link_counts.find(&entry);
                    let bytes = self.count_file(id, &entry, link_count);
                    totals.count_file(&entry, bytes);
                    self.offer(&mut finds, folder, &entry, bytes);
                }
            }
        });
        if listing.is_err() {
            self.tree.note(id, Note::SomethingIsMissing);
            if is_empty {
                self.tree.note(id, Note::CannotBeListed);
            }
        }
        totals
    }

    fn add_mount_point(&self, folder: &Folder, id: FolderId, name: &OsStr) {
        let Some(mount_point) = self.tree.add_subfolder(id, name, 0) else {
            self.tree.note(id, Note::SomethingIsMissing);
            return;
        };
        if self.mounts.is_known_as_remote(&folder.path.join(name)) {
            self.tree.note(mount_point, Note::IsRemote);
        }
        self.tree.note(mount_point, Note::IsMountPoint);
        self.tree.finish_own_entries(mount_point);
    }

    fn enter<'scope>(
        &'scope self,
        folder: &Folder,
        id: FolderId,
        entry: &DirEntryMeta,
        scope: &Scope<'scope>,
    ) -> u64 {
        let bytes = self.know_or_note(entry.meta.allocated, id);
        match self.tree.add_subfolder(id, &entry.name, bytes) {
            Some(subfolder_id) => {
                let subfolder = folder.subfolder(&entry.name, self.mounts);
                scope.spawn(move |scope| self.visit(&subfolder, subfolder_id, scope));
            }
            None => self.tree.note(id, Note::SomethingIsMissing),
        }
        bytes
    }

    fn count_file(&self, id: FolderId, entry: &DirEntryMeta, link_count: Option<u64>) -> u64 {
        let bytes = self.know_or_note(entry.meta.allocated, id);
        if !may_have_other_names(entry.meta.kind, link_count) {
            return bytes;
        }
        let file = LinkedFile::new(&entry.meta, bytes, link_count);
        let is_first_name = self.linked_files.record(file);
        if link_count.is_some() || !is_first_name {
            self.tree.note(id, Note::HoldsSharedFiles);
        }
        if is_first_name { bytes } else { 0 }
    }

    fn offer(&self, finds: &mut Finds, folder: &Folder, entry: &DirEntryMeta, bytes: u64) {
        if entry.meta.kind != Kind::File || bytes == 0 {
            return;
        }
        let modified = entry.meta.modified;
        let find_path = || folder.path.join(&entry.name);
        finds.largest.offer(bytes, modified, find_path);
        if self.a_year_ago.is_some_and(|limit| modified <= limit) {
            let old = &mut finds.largest_unchanged_for_a_year;
            old.offer(bytes, modified, find_path);
        }
    }

    fn know_or_note(&self, allocated: Option<u64>, id: FolderId) -> u64 {
        allocated.unwrap_or_else(|| {
            self.tree.note(id, Note::SomethingIsMissing);
            0
        })
    }

    fn lock_own_finds(&self) -> MutexGuard<'_, Finds> {
        lock(&self.finds_by_thread[rayon::current_thread_index().unwrap_or(0)])
    }

    fn conclude(self) -> Explored {
        let mut all = Finds::default();
        for finds in &self.finds_by_thread {
            let finds = std::mem::take(&mut *lock(finds));
            all.entries += finds.entries;
            all.largest.join(finds.largest);
            let old = finds.largest_unchanged_for_a_year;
            all.largest_unchanged_for_a_year.join(old);
        }
        Explored {
            largest: all.largest.list(),
            oldest: all.largest_unchanged_for_a_year.list(),
            entries: all.entries,
            is_complete: self.tree.read(self.tree.root()).state == FolderState::Read,
        }
    }
}
