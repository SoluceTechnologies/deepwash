use std::ffi::OsStr;
use std::fs;
use std::os::unix::ffi::OsStrExt;
use std::slice::from_ref;

use tempfile::TempDir;

use super::fixtures::{explore, explore_with, read_folder, start_walker_beside};
use crate::model::Size;
use crate::scan::FolderState;
use crate::scan::tests::fixtures::{sum_allocated, write_file};
use crate::scan::tests::unreadable::{
    FolderWithLimitedAccess, NAMES_ONLY, NO_ACCESS, permissions_do_not_apply_to_me,
};

#[test]
fn an_unreadable_folder_marks_every_folder_above_as_partly_read() {
    if permissions_do_not_apply_to_me() {
        return;
    }
    for (mode, state) in [
        (NO_ACCESS, FolderState::Unreadable),
        (NAMES_ONLY, FolderState::PartlyRead),
    ] {
        let sandbox = TempDir::new().unwrap();
        let root = sandbox.path();
        write_file(&root.join("around/beside/file"), 10_000);
        let limited = root.join("around/between/limited");
        let _limited_until_the_end = FolderWithLimitedAccess::create(limited.clone(), mode);

        let (tree, explored) = explore(root);

        let facts = read_folder(&tree, "around/between/limited");
        assert_eq!(facts.state, state);
        assert_eq!(facts.size, Size::AtLeast(sum_allocated(&[&limited])));
        for folder in ["around/between", "around"] {
            let facts = read_folder(&tree, folder);
            assert_eq!(facts.state, FolderState::PartlyRead, "{folder}");
            assert!(matches!(facts.size, Size::AtLeast(_)), "{folder}");
        }
        assert_eq!(tree.read(tree.root()).state, FolderState::PartlyRead);
        assert_eq!(read_folder(&tree, "around/beside").state, FolderState::Read);
        assert!(!explored.is_complete);
    }
}

#[test]
fn a_mount_is_never_asked_anything() {
    if permissions_do_not_apply_to_me() {
        return;
    }
    let sandbox = TempDir::new().unwrap();
    let folder = sandbox
        .path()
        .join("any-question-about-what-is-inside-fails");
    let server = folder.join("hidden");
    let _limited_until_the_end = FolderWithLimitedAccess::create(folder.clone(), NAMES_ONLY);

    let walker = start_walker_beside(&[(&server, true)]);
    let (tree, explored) = explore_with(&walker, sandbox.path());

    assert!(explored.is_complete);
    let inside = tree.list_subfolders(tree.list_subfolders(tree.root())[0]);
    assert_eq!(inside.len(), 1);
    assert_eq!(tree.find_path(inside[0]), server);
    assert_eq!(
        tree.read(inside[0]).state,
        FolderState::MountPoint { is_remote: true }
    );
}

#[test]
fn a_name_that_is_not_unicode_is_kept_and_entered() {
    let sandbox = TempDir::new().unwrap();
    let folder = sandbox.path().join(OsStr::from_bytes(b"caf\xe9"));
    if fs::create_dir(&folder).is_err() {
        return;
    }
    write_file(&folder.join("file"), 10);

    let (tree, explored) = explore(sandbox.path());

    let subfolders = tree.list_subfolders(tree.root());
    let paths: Vec<_> = subfolders.iter().map(|id| tree.find_path(*id)).collect();
    assert_eq!(paths.as_slice(), from_ref(&folder));
    assert_eq!(tree.read(subfolders[0]).files, 1);
    assert_eq!(explored.largest[0].path, folder.join("file"));
}
