use std::fs;
use std::io;
use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::thread;

use deepwash_core::platform::read_dir_meta;

use super::folders::ListedFolder;

#[derive(Clone, Copy)]
pub struct Variant {
    pub label: &'static str,
    count_entries: fn(&Path) -> io::Result<u64>,
}

pub const VARIANTS: [Variant; 3] = [
    Variant {
        label: "listing by deepwash",
        count_entries: list_with_deepwash,
    },
    Variant {
        label: "read_dir and symlink_metadata",
        count_entries: list_with_one_status_per_entry,
    },
    Variant {
        label: "names only",
        count_entries: list_names,
    },
];

impl Variant {
    pub fn count_all_entries(&self, folders: &[ListedFolder], threads: usize) -> io::Result<u64> {
        let next_folder = AtomicUsize::new(0);
        let work = || {
            let mut entries = 0;
            while let Some(folder) = folders.get(next_folder.fetch_add(1, Ordering::Relaxed)) {
                entries += (self.count_entries)(&folder.path)?;
            }
            io::Result::Ok(entries)
        };
        if threads == 1 {
            return work();
        }
        thread::scope(|scope| {
            let workers: Vec<_> = (0..threads).map(|_| scope.spawn(work)).collect();
            workers
                .into_iter()
                .map(|worker| {
                    worker
                        .join()
                        .map_err(|_| io::Error::other("a listing thread stopped"))?
                })
                .sum()
        })
    }
}

fn list_with_deepwash(folder: &Path) -> io::Result<u64> {
    let mut entries = 0;
    let mut first_error = None;
    read_dir_meta(folder, &mut |entry| match entry {
        Ok(_) => entries += 1,
        Err(error) => {
            first_error.get_or_insert(error);
        }
    })?;
    first_error.map_or(Ok(entries), Err)
}

fn list_with_one_status_per_entry(folder: &Path) -> io::Result<u64> {
    let mut entries = 0;
    for entry in fs::read_dir(folder)? {
        let entry = entry?;
        std::hint::black_box((entry.file_name(), fs::symlink_metadata(entry.path())?));
        entries += 1;
    }
    Ok(entries)
}

fn list_names(folder: &Path) -> io::Result<u64> {
    let mut entries = 0;
    for entry in fs::read_dir(folder)? {
        std::hint::black_box(entry?.file_name());
        entries += 1;
    }
    Ok(entries)
}
