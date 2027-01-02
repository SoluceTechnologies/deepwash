use std::sync::Mutex;
use std::time::SystemTime;

use super::linked_files::{LinkedFile, LinkedFiles};
use super::locking::lock;
use super::measure::Measured;
use crate::model::Size;
use crate::platform::{Kind, Meta};

#[derive(Default)]
struct Counts {
    bytes: u64,
    entries: u64,
    newest: Option<SystemTime>,
    unreadable_folders: u64,
    is_partial: bool,
}

impl Counts {
    fn add(&mut self, other: &Self) {
        self.bytes = self.bytes.saturating_add(other.bytes);
        self.entries += other.entries;
        self.newest = self.newest.max(other.newest);
        self.unreadable_folders += other.unreadable_folders;
        self.is_partial |= other.is_partial;
    }
}

#[derive(Default)]
pub struct FolderTotals {
    counts: Counts,
    linked_files: Vec<LinkedFile>,
}

impl FolderTotals {
    pub fn count_entry(&mut self, meta: &Meta, link_count: Option<u64>) {
        self.counts.entries += 1;
        self.count_space(meta, link_count);
    }

    pub fn count_space(&mut self, meta: &Meta, link_count: Option<u64>) {
        if meta.kind == Kind::File {
            self.counts.newest = self.counts.newest.max(Some(meta.modified));
        }
        let Some(allocated) = meta.allocated else {
            self.counts.is_partial = true;
            return;
        };
        if may_have_other_names(meta.kind, link_count) {
            self.linked_files
                .push(LinkedFile::new(meta, allocated, link_count));
        } else {
            self.counts.bytes = self.counts.bytes.saturating_add(allocated);
        }
    }

    pub fn mark_as_unreadable(&mut self) {
        self.counts.unreadable_folders = 1;
        self.counts.is_partial = true;
    }

    pub fn mark_as_skipped(&mut self) {
        self.counts.is_partial = true;
    }
}

pub fn may_have_other_names(kind: Kind, link_count: Option<u64>) -> bool {
    match link_count {
        Some(link_count) => kind != Kind::Dir && link_count > 1,
        None => kind == Kind::File,
    }
}

pub struct SharedTotals {
    counts_by_thread: Vec<Mutex<Counts>>,
    linked_files: LinkedFiles,
}

impl SharedTotals {
    pub fn for_threads(threads: usize) -> Self {
        Self {
            counts_by_thread: (0..threads).map(|_| Mutex::default()).collect(),
            linked_files: LinkedFiles::new(),
        }
    }

    pub fn merge(&self, folder: FolderTotals) {
        let own_slot = rayon::current_thread_index().unwrap_or(0);
        lock(&self.counts_by_thread[own_slot]).add(&folder.counts);
        for file in folder.linked_files {
            self.linked_files.record(file);
        }
    }

    pub fn conclude(&self) -> Measured {
        let mut counts = Counts::default();
        for thread_counts in &self.counts_by_thread {
            counts.add(&lock(thread_counts));
        }
        let linked = self.linked_files.sum_bytes();
        let bytes = counts.bytes.saturating_add(linked.recoverable);
        let size = if counts.is_partial {
            Size::AtLeast(bytes)
        } else if linked.has_unknown_link_count {
            Size::Estimated(bytes)
        } else {
            Size::Exact(bytes)
        };
        Measured {
            size,
            shared_bytes: linked.shared,
            entries: counts.entries,
            newest: counts.newest,
            unreadable_folders: counts.unreadable_folders,
        }
    }
}
