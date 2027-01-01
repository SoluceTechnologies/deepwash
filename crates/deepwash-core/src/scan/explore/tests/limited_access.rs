use std::os::unix::net::UnixListener;

use tempfile::TempDir;

use super::fixtures::{explore, explore_with, read_folder, start_walker_beside};
use crate::model::Size;
use crate::scan::FolderState;
use crate::scan::tests::fixtures::{measure, sum_allocated, write_file};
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
fn a_socket_and_a_pipe_are_counted_and_not_opened() {
    let sandbox = TempDir::new().unwrap();
    let root = sandbox.path();
    let _listener = UnixListener::bind(root.join("socket")).unwrap();
    let special_files = if cfg!(target_os = "linux") { 2 } else { 1 };
    #[cfg(target_os = "linux")]
    {
        let (fifo, mode) = (rustix::fs::FileType::Fifo, rustix::fs::Mode::RUSR);
        rustix::fs::mknodat(rustix::fs::CWD, root.join("pipe"), fifo, mode, 0).unwrap();
    }

    let (tree, explored) = explore(root);

    let whole = tree.read(tree.root());
    assert_eq!(
        (whole.files, explored.entries),
        (special_files, special_files)
    );
    assert_eq!((whole.state, whole.newest), (FolderState::Read, None));
    assert_eq!(whole.size, measure(root).size);
    assert!(explored.largest.is_empty());
}
