use std::fs;

use tempfile::TempDir;

use super::fixtures::{ONE_MEGABYTE, assert_complete, measure, sum_allocated, write_file};
use crate::model::Size;

#[test]
fn hard_link_inside_counts_once() {
    let sandbox = TempDir::new().unwrap();
    let root = sandbox.path();
    let (first, nested) = (root.join("first"), root.join("nested"));
    write_file(&first, 10 * ONE_MEGABYTE);
    fs::create_dir(&nested).unwrap();
    fs::hard_link(&first, root.join("second")).unwrap();
    fs::hard_link(&first, nested.join("third")).unwrap();

    let measured = measure(root);

    assert_complete(measured.size, sum_allocated(&[root, &nested, &first]));
    assert_eq!(measured.shared_bytes, 0);
    assert_eq!(measured.entries, 4);
}

#[test]
fn hard_link_with_a_name_outside_is_shared() {
    let sandbox = TempDir::new().unwrap();
    let measured_folder = sandbox.path().join("measured");
    let (inside, own) = (measured_folder.join("inside"), measured_folder.join("own"));
    write_file(&inside, 2 * ONE_MEGABYTE);
    write_file(&own, ONE_MEGABYTE);
    fs::hard_link(&inside, measured_folder.join("inside-again")).unwrap();
    fs::hard_link(&inside, sandbox.path().join("outside")).unwrap();

    let measured = measure(&measured_folder);

    assert_complete(measured.size, sum_allocated(&[&measured_folder, &own]));
    assert_eq!(measured.shared_bytes, sum_allocated(&[&inside]));
}

#[test]
fn plain_file_with_another_name_is_shared() {
    let sandbox = TempDir::new().unwrap();
    let file = sandbox.path().join("file");
    write_file(&file, 10_000);
    fs::hard_link(&file, sandbox.path().join("other-name")).unwrap();

    let measured = measure(&file);

    assert_eq!(measured.size, Size::Exact(0));
    assert_eq!(measured.shared_bytes, sum_allocated(&[&file]));
}
