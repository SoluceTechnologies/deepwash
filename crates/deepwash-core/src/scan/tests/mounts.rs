use tempfile::TempDir;

use super::fixtures::{
    assert_complete, discover_everything, start_walker_with_mounts, sum_allocated, write_file,
};
use crate::model::CancelToken;

#[test]
fn folder_that_is_a_mount_point_is_neither_entered_nor_counted() {
    let sandbox = TempDir::new().unwrap();
    let root = sandbox.path();
    let (nested, mounted) = (root.join("nested"), root.join("nested/mounted"));
    let sibling = nested.join("mounted-sibling");
    write_file(&mounted.join("file"), 10_000);
    write_file(&sibling, 10_000);

    let walker = start_walker_with_mounts(&[&mounted]);
    let measured = walker.measure(root, &CancelToken::new());

    assert_complete(measured.size, sum_allocated(&[root, &nested, &sibling]));
    assert_eq!(measured.entries, 2);
    assert_eq!(measured.unreadable_folders, 0);

    let (_, visited) = discover_everything(&walker, &[root.to_path_buf()]);
    assert_eq!(visited, [root.to_path_buf(), nested]);
}

#[test]
fn starting_folder_may_be_a_mount_point_but_mounts_below_it_are_left_out() {
    let sandbox = TempDir::new().unwrap();
    let root = sandbox.path();
    let (file, inner) = (root.join("file"), root.join("inner"));
    write_file(&file, 10_000);
    write_file(&inner.join("file"), 10_000);

    let walker = start_walker_with_mounts(&[root, &inner]);
    let measured = walker.measure(root, &CancelToken::new());

    assert_complete(measured.size, sum_allocated(&[root, &file]));
    assert_eq!(measured.entries, 1);

    let (_, visited) = discover_everything(&walker, &[root.to_path_buf()]);
    assert_eq!(visited, [root.to_path_buf()]);
}
