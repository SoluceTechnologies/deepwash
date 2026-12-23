use crate::{MIN_FILES, TemporaryTree};

#[test]
fn temporary_tree_is_removed_with_its_locked_folder() {
    let tree = TemporaryTree::generate(MIN_FILES, 1).unwrap();
    let root = tree.root().to_path_buf();
    assert!(root.is_dir());
    tree.remove().unwrap();
    assert!(!root.exists());
}

#[test]
fn dropped_temporary_tree_is_removed_too() {
    let root = TemporaryTree::generate(MIN_FILES, 1)
        .unwrap()
        .root()
        .to_path_buf();
    assert!(!root.exists());
}
