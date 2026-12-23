use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use crate::model::{CancelToken, Size};
use crate::platform::{DirEntryMeta, Kind, Mount, Mounts, metadata};
use crate::scan::{Discovery, Measured, NextFolders, Walker};

pub const ONE_MEGABYTE: usize = 1 << 20;

pub fn start_walker() -> Walker {
    start_walker_with_mounts(&[])
}

pub fn start_walker_with_threads(threads: usize) -> Walker {
    Walker::new(Some(threads), create_mount_table(&[])).unwrap()
}

pub fn start_walker_with_mounts(mount_points: &[&Path]) -> Walker {
    Walker::new(Some(4), create_mount_table(mount_points)).unwrap()
}

fn create_mount_table(mount_points: &[&Path]) -> Arc<Mounts> {
    let entries = [Path::new("/")]
        .iter()
        .chain(mount_points)
        .map(|path| Mount {
            path: path.to_path_buf(),
            is_remote: false,
        })
        .collect();
    Arc::new(Mounts::from_entries(entries).unwrap())
}

pub fn measure(path: &Path) -> Measured {
    start_walker().measure(path, &CancelToken::new())
}

pub fn write_file(path: &Path, bytes: usize) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, vec![1; bytes]).unwrap();
}

pub fn sum_allocated(paths: &[&Path]) -> u64 {
    paths
        .iter()
        .map(|path| metadata(path).unwrap().allocated.unwrap())
        .sum()
}

pub fn assert_complete(size: Size, expected_bytes: u64) {
    if cfg!(windows) {
        assert!(
            [Size::Exact(expected_bytes), Size::Estimated(expected_bytes)].contains(&size),
            "{size:?} instead of {expected_bytes}"
        );
    } else {
        assert_eq!(size, Size::Exact(expected_bytes));
    }
}

pub fn link_to_folder(target: &Path, link: &Path) {
    #[cfg(unix)]
    std::os::unix::fs::symlink(target, link).unwrap();
    #[cfg(windows)]
    std::os::windows::fs::symlink_dir(target, link).unwrap();
}

pub fn list_folder_names(listing: &[DirEntryMeta]) -> Vec<OsString> {
    listing
        .iter()
        .filter(|entry| entry.meta.kind == Kind::Dir)
        .map(|entry| entry.name.clone())
        .collect()
}

pub fn without_context(roots: &[PathBuf]) -> Vec<(PathBuf, ())> {
    roots.iter().map(|root| (root.clone(), ())).collect()
}

pub fn enter(names: Vec<OsString>) -> NextFolders<()> {
    NextFolders { names, context: () }
}

pub fn discover_everything(walker: &Walker, roots: &[PathBuf]) -> (Discovery, Vec<PathBuf>) {
    let visited = Mutex::new(Vec::new());
    let discovery = walker.discover(
        without_context(roots),
        &CancelToken::new(),
        &|folder, listing, ()| {
            visited.lock().unwrap().push(folder.to_path_buf());
            enter(list_folder_names(listing))
        },
    );
    let mut visited = visited.into_inner().unwrap();
    visited.sort();
    (discovery, visited)
}
