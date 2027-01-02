use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

use rustix::process::geteuid;
use tempfile::TempDir;

use super::fixtures::{discover_everything, measure, start_walker, sum_allocated, write_file};
use crate::model::Size;

pub const NO_ACCESS: u32 = 0o000;
pub const NAMES_ONLY: u32 = 0o444;
const FULL_ACCESS: u32 = 0o755;

pub struct FolderWithLimitedAccess(PathBuf);

impl FolderWithLimitedAccess {
    pub fn create(path: PathBuf, mode: u32) -> Self {
        write_file(&path.join("hidden"), 10_000);
        set_mode(&path, mode);
        Self(path)
    }
}

impl Drop for FolderWithLimitedAccess {
    fn drop(&mut self) {
        set_mode(&self.0, FULL_ACCESS);
    }
}

fn set_mode(path: &Path, mode: u32) {
    fs::set_permissions(path, fs::Permissions::from_mode(mode)).unwrap();
}

pub fn permissions_do_not_apply_to_me() -> bool {
    geteuid().is_root()
}

#[test]
fn folder_that_cannot_be_read_gives_at_least() {
    if permissions_do_not_apply_to_me() {
        return;
    }
    for mode in [NO_ACCESS, NAMES_ONLY] {
        let sandbox = TempDir::new().unwrap();
        let root = sandbox.path();
        let file = root.join("file");
        write_file(&file, 10_000);
        let limited = FolderWithLimitedAccess::create(root.join("limited"), mode);

        let measured = measure(root);

        let readable_bytes = sum_allocated(&[root, &file, &limited.0]);
        assert_eq!(measured.size, Size::AtLeast(readable_bytes), "{mode:o}");
        assert_eq!(measured.unreadable_folders, 1, "{mode:o}");
        assert_eq!(measured.entries, 2, "{mode:o}");
    }
}

#[test]
fn discovery_counts_folders_that_cannot_be_read() {
    if permissions_do_not_apply_to_me() {
        return;
    }
    let sandbox = TempDir::new().unwrap();
    let root = sandbox.path().to_path_buf();
    let _locked = FolderWithLimitedAccess::create(root.join("locked"), NO_ACCESS);
    let _names_only = FolderWithLimitedAccess::create(root.join("names-only"), NAMES_ONLY);

    let (discovery, visited) = discover_everything(&start_walker(), std::slice::from_ref(&root));

    assert_eq!(discovery.unreadable_folders.len(), 2);
    assert_eq!(visited, [root.clone(), root.join("names-only")]);
}
