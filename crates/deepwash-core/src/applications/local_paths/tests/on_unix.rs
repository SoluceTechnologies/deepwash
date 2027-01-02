use std::fs;
use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};

use tempfile::TempDir;

use crate::applications::local_paths::{LocalPaths, NotLocal};
use crate::platform::{Mount, Mounts, resolve_path};

struct Disk {
    _sandbox: TempDir,
    root: PathBuf,
    local: LocalPaths,
}

fn start_with_a_server() -> Disk {
    let sandbox = TempDir::new().unwrap();
    let root = resolve_path(sandbox.path()).unwrap();
    for folder in ["share/inside", "folder"] {
        fs::create_dir_all(root.join(folder)).unwrap();
    }
    let share = Mount {
        path: root.join("share"),
        is_known_as_remote: true,
        is_automount: false,
    };
    let mounts = Mounts::from_entries(vec![Mount::on_a_local_disk("/"), share]).unwrap();
    Disk {
        _sandbox: sandbox,
        local: LocalPaths::new(mounts, &root),
        root,
    }
}

#[test]
fn every_way_to_a_server_is_refused_before_it_is_asked() {
    let disk = start_with_a_server();
    let root = &disk.root;
    symlink(root.join("share"), root.join("folder/first")).unwrap();
    symlink("first/inside", root.join("folder/second")).unwrap();
    for path in [
        "share",
        "share/inside",
        "share/not there",
        "folder/first",
        "folder/second",
        "folder/../share",
    ] {
        let answer = disk.local.resolve(&root.join(path));
        assert!(
            matches!(&answer, Err(NotLocal::OnServer(mount)) if *mount == root.join("share")),
            "{path}: {answer:?}"
        );
    }
}

#[test]
fn a_local_path_is_resolved_as_the_system_does() {
    let disk = start_with_a_server();
    let root = &disk.root;
    fs::write(root.join("folder/file"), "text").unwrap();
    symlink("../folder/file", root.join("folder/link")).unwrap();
    for path in ["folder", "folder/file", "folder/link", "folder/../folder"] {
        let path = root.join(path);
        let wanted = resolve_path(&path).unwrap();
        assert_eq!(disk.local.resolve(&path).unwrap(), wanted);
    }
    let content = disk.local.read_start(&root.join("folder/link"), 2);
    assert_eq!(content.unwrap(), b"te");
}

#[test]
fn links_in_a_circle_and_missing_files_are_told_apart() {
    let disk = start_with_a_server();
    let circle = disk.root.join("folder/circle");
    symlink(&circle, &circle).unwrap();
    let answer = disk.local.resolve(&circle);
    assert!(matches!(answer, Err(NotLocal::Unreadable(_))));
    let answer = disk.local.resolve(Path::new("/no such folder/file"));
    assert!(matches!(answer, Err(NotLocal::Missing)));
}

#[test]
fn only_an_ordinary_file_is_opened() {
    let disk = start_with_a_server();
    for path in [disk.root.join("folder"), PathBuf::from("/dev/zero")] {
        let answer = disk.local.read_start(&path, 10);
        assert!(matches!(answer, Err(NotLocal::Unreadable(_))), "{path:?}");
    }
}

#[test]
fn a_link_that_leads_nowhere_is_not_a_missing_file() {
    let disk = start_with_a_server();
    let folder = disk.root.join("folder");
    symlink("/media/gone/disk", folder.join("gone")).unwrap();
    symlink("gone/inside", folder.join("through")).unwrap();
    symlink(&folder, folder.join("here")).unwrap();
    for (path, leads_nowhere) in [
        ("gone", true),
        ("gone/file", true),
        ("through", true),
        ("here/gone", true),
        ("here/file", false),
        ("here/here/file", false),
        ("file", false),
    ] {
        let problem = disk.local.resolve(&folder.join(path)).unwrap_err();
        assert!(problem.explain(&folder).is_none(), "{path}");
        let says_so = problem.to_string().contains("leads to a place");
        assert_eq!(says_so, leads_nowhere, "{path}: {problem}");
    }
}
