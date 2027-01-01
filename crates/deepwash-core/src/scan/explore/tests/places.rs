use std::fs;

use tempfile::TempDir;

use super::fixtures::{
    explore, explore_into, explore_with, find_folder, read_folder, start_walker_beside,
};
use crate::model::Size;
use crate::platform::{Mount, Mounts};
use crate::scan::explore::listing::{Listed, list_at_once};
use crate::scan::explore::tree::{FOLDERS_IN_A_BLOCK, Tree};
use crate::scan::folder::Folder;
use crate::scan::tests::fixtures::{start_walker, sum_allocated, write_file};
use crate::scan::{Exploration, FolderState};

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

#[test]
fn a_listing_that_asks_nothing_leaves_out_the_mount_only() {
    let sandbox = TempDir::new().unwrap();
    let root = sandbox.path();
    write_file(&root.join("disk/file"), 10);
    write_file(&root.join("beside/file"), 10);
    write_file(&root.join("file"), 10);
    let mounts = ["/".into(), root.join("disk")].map(Mount::on_a_local_disk);
    let mounts = Mounts::from_entries(mounts.into()).unwrap();
    let (mut entries, mut mount_points) = (Vec::new(), Vec::new());

    let folder = Folder::start(root.to_path_buf(), &mounts);
    list_at_once(&folder, &mounts, &mut |listed| match listed {
        Listed::Entry(entry) => entries.push(entry.name),
        Listed::MountPoint(name) => mount_points.push(name),
        Listed::Unreadable => panic!("everything can be read"),
    })
    .unwrap();

    entries.sort();
    assert_eq!(entries, ["beside", "file"]);
    assert_eq!(mount_points, ["disk"]);
}

#[test]
fn a_walk_without_room_for_every_folder_ends_as_partly_read() {
    let sandbox = TempDir::new().unwrap();
    let root = sandbox.path().join("explored");
    for index in 0..FOLDERS_IN_A_BLOCK + 10 {
        fs::create_dir_all(root.join(index.to_string())).unwrap();
    }

    let small = Exploration::fill(Tree::with_blocks(root, 1));
    let (tree, explored) = explore_into(&start_walker(), small);

    let whole = tree.read(tree.root());
    assert_eq!(whole.state, FolderState::PartlyRead);
    assert!(matches!(whole.size, Size::AtLeast(_)), "{whole:?}");
    assert!(!explored.is_complete);
    let listed = tree.list_subfolders(tree.root());
    assert_eq!(listed.len(), FOLDERS_IN_A_BLOCK - 1);
    let is_read = |folder| tree.read(folder).state == FolderState::Read;
    assert!(listed.into_iter().all(is_read));
}
