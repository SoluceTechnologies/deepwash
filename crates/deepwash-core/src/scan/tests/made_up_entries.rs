use std::fs;
use std::path::Path;
use std::time::UNIX_EPOCH;

use tempfile::TempDir;

use super::fixtures::write_file;
use crate::model::{FileIdentity, Size};
use crate::platform::{DirEntryMeta, Kind, Meta, metadata};
use crate::scan::link_count::LinkCountReader;
use crate::scan::totals::{FolderTotals, SharedTotals};

const SMALL: u64 = 4096;
const LARGE: usize = 1_000_000;

fn describe_file(file: u128, allocated: Option<u64>) -> Meta {
    Meta {
        identity: FileIdentity {
            volume: 1,
            file,
            created: None,
        },
        kind: Kind::File,
        allocated,
        len: SMALL,
        links: None,
        modified: UNIX_EPOCH,
        status_changed: None,
        owner_is_me: None,
    }
}

fn total(files: &[(Meta, Option<u64>)]) -> (Size, u64) {
    let shared_totals = SharedTotals::for_threads(1);
    for (file, link_count) in files {
        let mut folder_totals = FolderTotals::default();
        folder_totals.count_entry(file, *link_count);
        shared_totals.merge(folder_totals);
    }
    let measured = shared_totals.conclude();
    (measured.size, measured.shared_bytes)
}

#[test]
fn file_with_an_unknown_link_count_is_counted_once_and_makes_the_size_estimated() {
    let first = describe_file(1, Some(SMALL));
    let second = describe_file(2, Some(SMALL));
    let files = [(first.clone(), None), (first, None), (second, None)];
    assert_eq!(total(&files), (Size::Estimated(2 * SMALL), 0));
}

#[test]
fn link_counts_read_for_every_file_give_an_exact_size() {
    let alone = describe_file(1, Some(SMALL));
    let shared = describe_file(2, Some(SMALL));
    let files = [(alone, Some(1)), (shared, Some(2))];
    assert_eq!(total(&files), (Size::Exact(SMALL), SMALL));
}

#[test]
fn link_count_read_under_one_name_applies_to_the_other_names() {
    let file = describe_file(1, Some(SMALL));
    for link_counts in [[None, Some(2)], [Some(2), None]] {
        let files = link_counts.map(|link_count| (file.clone(), link_count));
        assert_eq!(total(&files), (Size::Exact(SMALL), 0));
    }
}

#[test]
fn largest_size_wins_when_a_listing_is_late_for_one_name() {
    let (late, current) = (describe_file(1, Some(0)), describe_file(1, Some(SMALL)));
    let files = [(late, Some(2)), (current, Some(2))];
    assert_eq!(total(&files), (Size::Exact(SMALL), 0));
}

#[test]
fn same_file_number_on_another_volume_is_another_file() {
    let file = describe_file(1, Some(SMALL));
    let mut on_other_volume = file.clone();
    on_other_volume.identity.volume = 2;
    let files = [(file, Some(2)), (on_other_volume, Some(2))];
    assert_eq!(total(&files), (Size::Exact(0), 2 * SMALL));
}

#[test]
fn file_without_a_known_size_gives_at_least() {
    let known = describe_file(1, Some(SMALL));
    let unknown = describe_file(2, None);
    let files = [(known, None), (unknown, Some(1))];
    assert_eq!(total(&files), (Size::AtLeast(SMALL), 0));
}

#[test]
fn link_with_an_unknown_link_count_keeps_the_size_exact() {
    let mut link = describe_file(1, Some(0));
    link.kind = Kind::Symlink;
    assert_eq!(total(&[(link, None)]), (Size::Exact(0), 0));
}

fn read_link_count_missing_from_listing(folder: &Path, bytes: usize) -> Option<u64> {
    let file = folder.join("file");
    write_file(&file, bytes);
    fs::hard_link(&file, folder.join("other-name")).unwrap();
    let entry = DirEntryMeta {
        name: "file".into(),
        meta: Meta {
            links: None,
            ..metadata(&file).unwrap()
        },
    };
    LinkCountReader::for_folder(folder).find(&entry)
}

#[test]
fn missing_link_count_is_read_for_large_files_only() {
    let sandbox = TempDir::new().unwrap();
    let read =
        |name, bytes| read_link_count_missing_from_listing(&sandbox.path().join(name), bytes);
    assert_eq!(read("large", LARGE), Some(2));
    assert_eq!(read("small", LARGE - 1), None);
}

#[test]
fn missing_link_count_is_read_for_every_file_of_a_package_store() {
    let sandbox = TempDir::new().unwrap();
    let read = |name| read_link_count_missing_from_listing(&sandbox.path().join(name), 10);
    assert_eq!(read("node_modules/.pnpm/package/lib"), Some(2));
    assert_eq!(read("node_modules/package"), None);
    assert_eq!(read(".pnpm/package"), None);
}

#[test]
fn folder_with_subfolders_is_not_taken_for_a_file_with_several_names() {
    let mut folder = describe_file(1, Some(SMALL));
    folder.kind = Kind::Dir;
    let link_count_of_a_folder_with_two_subfolders = Some(4);
    let entries = [(folder, link_count_of_a_folder_with_two_subfolders)];
    assert_eq!(total(&entries), (Size::Exact(SMALL), 0));
}

#[test]
fn name_added_outside_during_the_walk_makes_the_file_shared() {
    let file = describe_file(1, Some(SMALL));
    for link_counts in [[Some(2), Some(3)], [Some(3), Some(2)]] {
        let files = link_counts.map(|link_count| (file.clone(), link_count));
        assert_eq!(total(&files), (Size::Exact(0), SMALL));
    }
}

#[test]
fn file_seen_under_more_names_than_declared_is_counted_once() {
    let file = describe_file(1, Some(SMALL));
    let files = [Some(2), Some(2), Some(2)].map(|link_count| (file.clone(), link_count));
    assert_eq!(total(&files), (Size::Exact(SMALL), 0));
}
