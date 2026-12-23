use std::fs;
use std::path::Path;

use super::tree_entries::Entries;
use crate::layout::UNREADABLE_FOLDER;
use crate::{MIN_FILES, TemporaryTree};

#[test]
fn file_count_is_exact() {
    for files in [MIN_FILES, 3000, 45_000] {
        let tree = TemporaryTree::generate(files, 3).unwrap();
        let listed_files = tree
            .list_entries()
            .values()
            .filter(|(file_type, _)| file_type.is_file())
            .count() as u64;
        let is_locked = cfg!(unix) && fs::read_dir(tree.root().join(UNREADABLE_FOLDER)).is_err();
        let hidden_files = u64::from(is_locked);
        assert_eq!(listed_files + hidden_files, files);
    }
}

#[cfg(unix)]
fn sum_allocated_bytes(root: &Path, entries: &Entries) -> u64 {
    use std::os::unix::fs::MetadataExt;
    let mut seen_files = std::collections::HashSet::new();
    entries
        .keys()
        .map(|path| fs::symlink_metadata(root.join(path)).unwrap())
        .filter(|metadata| metadata.is_dir() || seen_files.insert((metadata.dev(), metadata.ino())))
        .map(|metadata| metadata.blocks() * 512)
        .sum()
}

#[cfg(not(unix))]
fn sum_file_lengths(root: &Path, entries: &Entries) -> u64 {
    entries
        .iter()
        .filter(|(_, (file_type, _))| file_type.is_file())
        .map(|(path, _)| fs::metadata(root.join(path)).unwrap().len())
        .sum()
}

#[test]
fn totals_cover_readable_entries() {
    let tree = TemporaryTree::generate(2000, 4).unwrap();
    let entries = tree.list_entries();
    assert_eq!(tree.truth.entries, entries.len() as u64);
    #[cfg(unix)]
    let expected_bytes = sum_allocated_bytes(tree.root(), &entries);
    #[cfg(not(unix))]
    let expected_bytes = sum_file_lengths(tree.root(), &entries);
    assert_eq!(tree.truth.allocated_bytes, expected_bytes);
}

#[cfg(windows)]
#[test]
fn windows_totals_are_file_lengths_and_count_a_hard_link_once_per_name() {
    let folder = tempfile::TempDir::new().unwrap();
    let first_name = folder.path().join("first-name");
    let second_name = folder.path().join("second-name");
    fs::write(&first_name, "five!").unwrap();
    fs::hard_link(&first_name, &second_name).unwrap();

    let mut sizes = crate::platform::SizeCounter::default();
    sizes.count_entry(&fs::metadata(&first_name).unwrap());
    sizes.count_entry(&fs::metadata(&second_name).unwrap());

    assert_eq!(sizes.total_bytes(), 10);
}
