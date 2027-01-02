use std::collections::BTreeMap;
use std::ffi::OsString;
use std::fs::{self, Permissions};
use std::io;
use std::os::unix::fs::{PermissionsExt, symlink};
use std::os::unix::net::UnixListener;
use std::path::Path;

use tempfile::TempDir;

use super::list_folder_in_steps;
use crate::platform::{DirEntryMeta, Meta, read_dir_meta};

type Listing = fn(&Path, &mut dyn FnMut(io::Result<DirEntryMeta>)) -> io::Result<()>;

fn list(folder: &Path, listing: Listing) -> io::Result<BTreeMap<OsString, Meta>> {
    let mut entries = BTreeMap::new();
    listing(folder, &mut |entry| {
        let entry = entry.unwrap();
        entries.insert(entry.name, entry.meta);
    })?;
    Ok(entries)
}

#[test]
fn both_ways_to_list_a_folder_give_the_same_entries() {
    let sandbox = TempDir::new().unwrap();
    fs::write(sandbox.path().join("file"), "content").unwrap();
    fs::create_dir(sandbox.path().join("folder")).unwrap();
    symlink("nowhere", sandbox.path().join("link")).unwrap();
    let unreadable = sandbox.path().join("unreadable");
    fs::write(&unreadable, "content").unwrap();
    fs::set_permissions(&unreadable, Permissions::from_mode(0o000)).unwrap();
    let _listener = UnixListener::bind(sandbox.path().join("socket")).unwrap();
    let usual = list(sandbox.path(), read_dir_meta).unwrap();
    assert_eq!(usual.len(), 5);
    assert_eq!(list(sandbox.path(), list_folder_in_steps).unwrap(), usual);
}

#[test]
fn a_link_to_a_folder_is_not_listed() {
    let sandbox = TempDir::new().unwrap();
    fs::create_dir(sandbox.path().join("folder")).unwrap();
    let link = sandbox.path().join("link");
    symlink("folder", &link).unwrap();
    assert!(list(&link, list_folder_in_steps).is_err());
}
