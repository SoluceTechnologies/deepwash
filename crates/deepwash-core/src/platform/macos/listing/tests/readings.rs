use std::collections::BTreeMap;
use std::ffi::OsString;
use std::io;
use std::path::Path;

use crate::platform::bulk_listing::BulkOutcome;
use crate::platform::macos::listing::{list_in_bulk, open_folder};
use crate::platform::unix::list_one_by_one;
use crate::platform::{DirEntryMeta, Meta};

pub type Entries = BTreeMap<OsString, Meta>;

#[derive(Debug, Default, PartialEq, Eq)]
struct Reading {
    entries: Entries,
    failures: usize,
}

fn collect(
    list: impl FnOnce(&mut dyn FnMut(io::Result<DirEntryMeta>)) -> io::Result<()>,
) -> Reading {
    let mut reading = Reading::default();
    list(&mut |entry| match entry {
        Ok(entry) => {
            let previous = reading.entries.insert(entry.name, entry.meta);
            assert!(previous.is_none(), "an entry was listed twice");
        }
        Err(_) => reading.failures += 1,
    })
    .unwrap();
    reading
}

fn read_in_bulk(folder: &Path) -> Reading {
    let folder = open_folder(folder).unwrap();
    collect(|each| {
        assert_eq!(list_in_bulk(&folder, each)?, BulkOutcome::Complete);
        Ok(())
    })
}

fn read_one_by_one(folder: &Path) -> Reading {
    let folder = open_folder(folder).unwrap();
    collect(|each| list_one_by_one(folder, each))
}

pub fn compare_everything(folder: &Path) -> Entries {
    let before = read_one_by_one(folder);
    let in_bulk = read_in_bulk(folder);
    let after = read_one_by_one(folder);
    assert_eq!(before, after, "the folder changed during the test");
    assert_eq!(in_bulk, before);
    assert_eq!(in_bulk.failures, 0);
    in_bulk.entries
}

pub fn compare_unchanged_entries(folder: &Path) -> Entries {
    let before = read_one_by_one(folder).entries;
    let in_bulk = read_in_bulk(folder).entries;
    let after = read_one_by_one(folder).entries;
    for (name, expected) in &before {
        if after.get(name) == Some(expected) {
            assert_eq!(in_bulk.get(name), Some(expected), "{}", name.display());
        }
    }
    in_bulk
}
