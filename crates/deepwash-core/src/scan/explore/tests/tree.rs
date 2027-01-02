use std::ffi::OsStr;
use std::path::Path;

use crate::model::Size;
use crate::scan::FolderState;
use crate::scan::explore::node::{Node, Note, OwnTotals};
use crate::scan::explore::tree::{FOLDERS_IN_A_BLOCK, Tree};

const SOME_BYTES: OwnTotals = OwnTotals {
    bytes: 100,
    files: 1,
    newest: None,
    imprint: 0,
};

#[test]
fn the_size_is_at_least_until_the_walk_ends() {
    let tree = Tree::new("/work".into());
    let root = tree.root();
    assert_eq!(tree.read(root).state, FolderState::Walking);
    assert_eq!(tree.read(root).size, Size::AtLeast(0));

    let folder = tree
        .add_subfolder(root, OsStr::new("folder"), 0, None)
        .unwrap();
    let deep = tree
        .add_subfolder(folder, OsStr::new("deep"), 0, None)
        .unwrap();
    tree.add_upwards(deep, &SOME_BYTES);
    tree.finish_own_entries(root);
    tree.finish_own_entries(folder);
    for waiting in [root, folder, deep] {
        assert_eq!(tree.read(waiting).state, FolderState::Walking);
        assert_eq!(tree.read(waiting).size, Size::AtLeast(100));
    }

    tree.finish_own_entries(deep);
    for ended in [root, folder, deep] {
        assert_eq!(tree.read(ended).state, FolderState::Read);
        assert_eq!(tree.read(ended).size, Size::Exact(100));
    }
}

#[test]
fn what_is_missing_in_a_folder_is_told_above_and_not_beside() {
    let tree = Tree::new("/work".into());
    let root = tree.root();
    let whole = tree
        .add_subfolder(root, OsStr::new("whole"), 0, None)
        .unwrap();
    let partial = tree
        .add_subfolder(root, OsStr::new("partial"), 0, None)
        .unwrap();
    tree.note(partial, Note::SomethingIsMissing);
    for folder in [partial, whole, root] {
        tree.finish_own_entries(folder);
    }
    assert_eq!(tree.read(whole).state, FolderState::Read);
    assert_eq!(tree.read(partial).state, FolderState::PartlyRead);
    assert_eq!(tree.read(root).state, FolderState::PartlyRead);
}

#[test]
fn paths_and_parents_lead_back_to_the_explored_folder() {
    let tree = Tree::new("/work".into());
    let root = tree.root();
    let folder = tree
        .add_subfolder(root, OsStr::new("folder"), 0, None)
        .unwrap();
    let deep = tree
        .add_subfolder(folder, OsStr::new("deep"), 0, None)
        .unwrap();
    let beside = tree
        .add_subfolder(root, OsStr::new("beside"), 0, None)
        .unwrap();

    assert_eq!(tree.find_path(deep), Path::new("/work/folder/deep"));
    assert_eq!(tree.find_path(root), Path::new("/work"));
    assert_eq!(tree.find_parent(deep), Some(folder));
    assert_eq!(tree.find_parent(folder), Some(root));
    assert_eq!(tree.find_parent(root), None);
    let mut subfolders = tree.list_subfolders(root);
    subfolders.sort_by_key(|subfolder| tree.find_path(*subfolder));
    assert_eq!(subfolders, [beside, folder]);
}

#[test]
fn a_tree_without_room_left_refuses_a_folder_and_keeps_the_others() {
    let tree = Tree::with_blocks("/work".into(), 2);
    let root = tree.root();
    let room = 2 * FOLDERS_IN_A_BLOCK - 1;
    for index in 0..room {
        let name = index.to_string();
        assert!(
            tree.add_subfolder(root, OsStr::new(&name), 0, None)
                .is_some()
        );
    }
    for _ in 0..2 {
        assert_eq!(tree.add_subfolder(root, OsStr::new("more"), 0, None), None);
    }
    let subfolders = tree.list_subfolders(root);
    assert_eq!(subfolders.len(), room);
    assert_eq!(
        tree.find_path(subfolders[0]),
        Path::new("/work").join((room - 1).to_string())
    );
}

#[test]
fn a_folder_linked_to_itself_ends_every_way_through_the_tree() {
    let tree = Tree::new("/work".into());
    let looped = tree.add_linked_to_itself(OsStr::new("looped"));

    assert_eq!(tree.list_subfolders(tree.root()), [looped]);
    assert_eq!(tree.find_parent(looped), None);
    assert_eq!(tree.find_path(looped), Path::new("looped"));
    tree.add_upwards(looped, &SOME_BYTES);
    tree.finish_own_entries(looped);
    assert_eq!(tree.read(looped).size, Size::Exact(100));
}

#[test]
fn a_shared_file_found_late_is_told_to_the_folders_above_that_have_ended() {
    let tree = Tree::new("/work".into());
    let root = tree.root();
    let add = |parent, name: &str| {
        tree.add_subfolder(parent, OsStr::new(name), 0, None)
            .unwrap()
    };
    let around = add(root, "around");
    let (first, beside) = (add(around, "first"), add(around, "beside"));
    for folder in [first, beside, around] {
        tree.finish_own_entries(folder);
    }

    tree.note_shared_files_upwards(first);
    assert!(tree.read(first).holds_shared_files);
    assert!(tree.read(around).holds_shared_files);
    assert!(!tree.read(beside).holds_shared_files);

    tree.finish_own_entries(root);
    assert!(tree.read(root).holds_shared_files);
    assert_eq!(tree.read(root).state, FolderState::Read);
}

#[test]
fn a_mount_point_is_known_as_one_and_is_not_waited_for() {
    let tree = Tree::new("/work".into());
    let root = tree.root();
    for is_remote in [false, true] {
        let not_yet_in_the_tree = Node::new_mount_point("disk".into(), root, is_remote);
        let state = not_yet_in_the_tree.read().state;
        assert_eq!(state, FolderState::MountPoint { is_remote });

        let mount = tree.add_mount_point(root, OsStr::new("disk"), is_remote);
        let state = tree.read(mount.unwrap()).state;
        assert_eq!(state, FolderState::MountPoint { is_remote });
    }
    tree.finish_own_entries(root);
    assert_eq!(tree.read(root).state, FolderState::Read);
}

#[test]
fn a_total_too_large_for_its_number_stays_at_the_largest() {
    let tree = Tree::new("/work".into());
    let nearly_full = OwnTotals {
        bytes: u64::MAX - 10,
        ..OwnTotals::default()
    };
    for totals in [nearly_full, SOME_BYTES, SOME_BYTES] {
        tree.add_upwards(tree.root(), &totals);
    }
    assert_eq!(tree.read(tree.root()).size, Size::AtLeast(u64::MAX));
}
