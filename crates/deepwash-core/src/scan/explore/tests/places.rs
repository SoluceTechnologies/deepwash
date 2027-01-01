use tempfile::TempDir;

use super::fixtures::{explore, explore_with, find_folder, read_folder, start_walker_beside};
use crate::model::Size;
use crate::scan::FolderState;
use crate::scan::tests::fixtures::{sum_allocated, write_file};

#[test]
fn a_mount_is_listed_and_not_entered() {
    let sandbox = TempDir::new().unwrap();
    let root = sandbox.path();
    let (nested, sibling) = (root.join("nested"), root.join("nested/file"));
    let (disk, server) = (nested.join("disk"), nested.join("server"));
    write_file(&sibling, 10_000);
    write_file(&disk.join("inside/file"), 10_000);
    write_file(&server.join("inside/file"), 10_000);

    let walker = start_walker_beside(&[(&disk, false), (&server, true)]);
    let (tree, explored) = explore_with(&walker, root);

    for (name, is_remote) in [("nested/disk", false), ("nested/server", true)] {
        let facts = read_folder(&tree, name);
        assert_eq!(facts.state, FolderState::MountPoint { is_remote }, "{name}");
        assert_eq!((facts.size, facts.files), (Size::Unknown, 0), "{name}");
        assert!(tree.list_subfolders(find_folder(&tree, name)).is_empty());
    }
    let whole = tree.read(tree.root());
    assert_eq!(whole.state, FolderState::Read);
    assert_eq!(
        whole.size,
        Size::Exact(sum_allocated(&[root, &nested, &sibling]))
    );
    assert_eq!((explored.entries, explored.is_complete), (2, true));
}

#[test]
fn the_explored_folder_may_be_a_mount_itself() {
    let sandbox = TempDir::new().unwrap();
    let file = sandbox.path().join("file");
    write_file(&file, 10_000);

    let walker = start_walker_beside(&[(sandbox.path(), false)]);
    let (tree, _) = explore_with(&walker, sandbox.path());

    let whole = tree.read(tree.root());
    assert_eq!(whole.state, FolderState::Read);
    assert_eq!(
        whole.size,
        Size::Exact(sum_allocated(&[sandbox.path(), &file]))
    );
}

#[test]
fn a_missing_folder_is_unreadable_and_not_empty() {
    let sandbox = TempDir::new().unwrap();

    let (tree, explored) = explore(&sandbox.path().join("missing"));

    let whole = tree.read(tree.root());
    assert_eq!(whole.state, FolderState::Unreadable);
    assert_eq!(whole.size, Size::AtLeast(0));
    assert!(!explored.is_complete);
}
