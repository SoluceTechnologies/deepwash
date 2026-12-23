use std::fs;
use std::time::{Duration, SystemTime};

use tempfile::TempDir;

use super::fixtures::{assert_complete, link_to_folder, measure, sum_allocated, write_file};
use crate::model::Size;
use crate::scan::Measured;

#[test]
fn folder_size_includes_the_folder_and_everything_below() {
    let sandbox = TempDir::new().unwrap();
    let root = sandbox.path();
    let (nested, deepest) = (root.join("nested"), root.join("nested/deepest"));
    let (large, small) = (root.join("large"), deepest.join("small"));
    write_file(&large, 100_000);
    write_file(&small, 10);

    let measured = measure(root);

    let expected = sum_allocated(&[root, &nested, &deepest, &large, &small]);
    assert_complete(measured.size, expected);
    assert_eq!(measured.entries, 4);
    assert_eq!(measured.shared_bytes, 0);
    assert_eq!(measured.unreadable_folders, 0);
}

#[test]
fn plain_file_measures_itself() {
    let sandbox = TempDir::new().unwrap();
    let file = sandbox.path().join("file");
    write_file(&file, 100_000);

    let measured = measure(&file);

    assert_eq!(measured.size, Size::Exact(sum_allocated(&[&file])));
    assert_eq!(measured.entries, 0);
    let modified = fs::metadata(&file).unwrap().modified().unwrap();
    assert_eq!(measured.newest, Some(modified));
}

#[test]
fn symlink_is_not_followed() {
    let sandbox = TempDir::new().unwrap();
    let outside = sandbox.path().join("outside");
    write_file(&outside.join("large"), 1_000_000);
    let measured_folder = sandbox.path().join("measured");
    fs::create_dir(&measured_folder).unwrap();
    let link = measured_folder.join("link");
    link_to_folder(&outside, &link);

    let measured = measure(&measured_folder);
    assert_complete(measured.size, sum_allocated(&[&measured_folder, &link]));
    assert_eq!(measured.entries, 1);
    assert_eq!(measured.newest, None);

    let measured_link = measure(&link);
    assert_eq!(measured_link.size, Size::Exact(sum_allocated(&[&link])));
    assert_eq!(measured_link.entries, 0);
}

#[test]
fn missing_path_has_an_unknown_size() {
    let sandbox = TempDir::new().unwrap();
    let expected = Measured {
        size: Size::Unknown,
        shared_bytes: 0,
        entries: 0,
        newest: None,
        unreadable_folders: 0,
    };
    assert_eq!(measure(&sandbox.path().join("missing")), expected);
}

#[test]
fn newest_is_the_latest_date_among_regular_files() {
    let sandbox = TempDir::new().unwrap();
    let latest = SystemTime::UNIX_EPOCH + Duration::from_secs(1_700_000_000);
    for (name, age_in_seconds) in [("a/old", 500), ("b/latest", 0), ("c/older", 900)] {
        let path = sandbox.path().join(name);
        write_file(&path, 10);
        let modified = latest - Duration::from_secs(age_in_seconds);
        let file = fs::File::options().write(true).open(&path).unwrap();
        file.set_modified(modified).unwrap();
    }
    assert_eq!(measure(sandbox.path()).newest, Some(latest));
}

#[test]
fn folder_without_files_has_no_newest_date() {
    let sandbox = TempDir::new().unwrap();
    fs::create_dir(sandbox.path().join("empty")).unwrap();
    assert_eq!(measure(sandbox.path()).newest, None);
}
