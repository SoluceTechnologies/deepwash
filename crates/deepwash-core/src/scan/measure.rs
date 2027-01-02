use std::ffi::OsStr;
use std::io;
use std::path::Path;
use std::time::SystemTime;

use rayon::{Scope, ThreadPool};

use super::folder::Folder;
use super::link_count::LinkCountReader;
use super::listing::{Listed, list_folder};
use super::totals::{FolderTotals, SharedTotals};
use crate::model::{CancelToken, Size};
use crate::platform::{DirEntryMeta, Kind, Meta, Mounts, metadata};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Measured {
    pub size: Size,
    pub shared_bytes: u64,
    pub entries: u64,
    pub newest: Option<SystemTime>,
    pub unreadable_folders: u64,
}

impl Measured {
    fn unknown() -> Self {
        Self::told(Size::Unknown)
    }

    pub(crate) fn told(size: Size) -> Self {
        Self {
            size,
            shared_bytes: 0,
            entries: 0,
            newest: None,
            unreadable_folders: 0,
        }
    }

    pub(crate) fn leave_out_the_folder(self, folder: &Meta) -> Self {
        let own = folder.allocated.unwrap_or_default();
        Self {
            size: self.size.leave_out(own),
            ..self
        }
    }
}

pub enum Sight<'a> {
    Entry(&'a DirEntryMeta),
    MountPoint(&'a OsStr),
    Unreadable(io::Error),
}

pub fn measure(
    pool: &ThreadPool,
    mounts: &Mounts,
    path: &Path,
    cancel: &CancelToken,
    look: &(impl Fn(&Path, Sight) + Sync),
) -> Measured {
    let Ok(start) = metadata(path) else {
        return Measured::unknown();
    };
    let walk = MeasureWalk {
        mounts,
        cancel,
        look,
        totals: SharedTotals::for_threads(pool.current_num_threads()),
    };
    pool.scope(|scope| walk.visit_start(path, &start, scope));
    walk.totals.conclude()
}

struct MeasureWalk<'a, Look> {
    mounts: &'a Mounts,
    cancel: &'a CancelToken,
    look: &'a Look,
    totals: SharedTotals,
}

impl<Look: Fn(&Path, Sight) + Sync> MeasureWalk<'_, Look> {
    fn visit_start<'scope>(&'scope self, path: &Path, start: &Meta, scope: &Scope<'scope>) {
        let mut totals = FolderTotals::default();
        totals.count_space(start, start.links);
        self.totals.merge(totals);
        if start.kind == Kind::Dir {
            self.visit(&Folder::start(path.to_path_buf(), self.mounts), scope);
        }
    }

    fn visit<'scope>(&'scope self, folder: &Folder, scope: &Scope<'scope>) {
        let mut totals = FolderTotals::default();
        if self.cancel.is_cancelled() {
            totals.mark_as_skipped();
        } else {
            self.count_entries(folder, scope, &mut totals);
        }
        self.totals.merge(totals);
    }

    fn count_entries<'scope>(
        &'scope self,
        folder: &Folder,
        scope: &Scope<'scope>,
        totals: &mut FolderTotals,
    ) {
        let link_counts = LinkCountReader::for_folder(&folder.path);
        let mut has_unreadable_entry = false;
        let listing = list_folder(folder, self.mounts, &mut |listed| {
            let entry = match listed {
                Listed::Entry(entry) => entry,
                Listed::MountPoint(name) => {
                    (self.look)(&folder.path, Sight::MountPoint(&name));
                    return;
                }
                Listed::Unreadable(error) => {
                    has_unreadable_entry = true;
                    (self.look)(&folder.path, Sight::Unreadable(error));
                    return;
                }
            };
            (self.look)(&folder.path, Sight::Entry(&entry));
            totals.count_entry(&entry.meta, link_counts.find(&entry));
            if entry.meta.kind == Kind::Dir {
                let subfolder = folder.subfolder(&entry.name, self.mounts);
                scope.spawn(move |scope| self.visit(&subfolder, scope));
            }
        });
        if listing.is_err() || has_unreadable_entry {
            totals.mark_as_unreadable();
        }
        if let Err(error) = listing {
            (self.look)(&folder.path, Sight::Unreadable(error));
        }
    }
}
