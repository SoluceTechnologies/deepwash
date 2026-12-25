use std::fs;
use std::path::Path;

use tempfile::TempDir;

use super::replace::write_then_move;
use super::{OwnFileError, number_file, replace_file, replace_private_file, rotate_files};
use crate::test_dirs::make_dirs;

fn list_names(folder: &Path) -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(folder)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
}

#[test]
fn a_file_is_replaced_without_leaving_a_temporary_file() {
    let sandbox = TempDir::new().unwrap();
    let dirs = make_dirs(sandbox.path());
    let file = dirs.config.join("config.toml");

    replace_file(&dirs, &file, b"first").unwrap();
    replace_file(&dirs, &file, b"second").unwrap();

    assert_eq!(fs::read(&file).unwrap(), b"second");
    assert_eq!(list_names(&dirs.config), ["config.toml"]);
}

#[test]
fn a_file_outside_the_own_folders_is_never_touched() {
    let sandbox = TempDir::new().unwrap();
    let dirs = make_dirs(sandbox.path());
    fs::create_dir_all(&dirs.config).unwrap();
    let outside = sandbox.path().join("precious");
    fs::write(&outside, "keep me").unwrap();
    let escaping = dirs.config.join("..").join("precious");

    for file in [&outside, &escaping, &dirs.config] {
        assert!(matches!(
            replace_file(&dirs, file, b"gone"),
            Err(OwnFileError::OutsideOwnFolders { .. })
        ));
        assert!(matches!(
            replace_private_file(&dirs, file, b"gone"),
            Err(OwnFileError::OutsideOwnFolders { .. })
        ));
        assert!(matches!(
            rotate_files(&dirs, file, 2),
            Err(OwnFileError::OutsideOwnFolders { .. })
        ));
    }
    assert_eq!(fs::read_to_string(&outside).unwrap(), "keep me");
}

#[test]
fn a_read_only_file_is_not_replaced() {
    let sandbox = TempDir::new().unwrap();
    let dirs = make_dirs(sandbox.path());
    let file = dirs.config.join("config.toml");
    replace_file(&dirs, &file, b"first").unwrap();
    let writable = fs::metadata(&file).unwrap().permissions();
    let mut read_only = writable.clone();
    read_only.set_readonly(true);
    fs::set_permissions(&file, read_only).unwrap();

    assert!(replace_file(&dirs, &file, b"second").is_err());
    assert_eq!(fs::read(&file).unwrap(), b"first");
    assert_eq!(list_names(&dirs.config), ["config.toml"]);

    fs::set_permissions(&file, writable).unwrap();
}

#[cfg(unix)]
#[test]
fn a_linked_file_keeps_its_link_and_permissions() {
    use std::os::unix::fs::{PermissionsExt, symlink};

    let sandbox = TempDir::new().unwrap();
    let dirs = make_dirs(sandbox.path());
    fs::create_dir_all(&dirs.config).unwrap();
    let target = sandbox.path().join("dotfiles.toml");
    fs::write(&target, "first").unwrap();
    fs::set_permissions(&target, fs::Permissions::from_mode(0o640)).unwrap();
    let link = dirs.config.join("config.toml");
    symlink(&target, &link).unwrap();

    replace_file(&dirs, &link, b"second").unwrap();

    assert!(fs::symlink_metadata(&link).unwrap().is_symlink());
    assert_eq!(fs::read_to_string(&target).unwrap(), "second");
    let mode = fs::metadata(&target).unwrap().permissions().mode();
    assert_eq!(mode & 0o777, 0o640);
}

#[test]
fn rotation_drops_only_the_oldest_file() {
    let sandbox = TempDir::new().unwrap();
    let dirs = make_dirs(sandbox.path());
    let file = dirs.state.join("journal.jsonl");
    fs::create_dir_all(&dirs.state).unwrap();

    for content in ["a", "b", "c", "d"] {
        fs::write(&file, content).unwrap();
        rotate_files(&dirs, &file, 3).unwrap();
    }

    assert_eq!(
        list_names(&dirs.state),
        ["journal.1.jsonl", "journal.2.jsonl"]
    );
    assert_eq!(fs::read_to_string(number_file(&file, 1)).unwrap(), "d");
    assert_eq!(fs::read_to_string(number_file(&file, 2)).unwrap(), "c");
}

#[test]
fn a_file_already_at_the_temporary_name_is_left_alone() {
    let sandbox = TempDir::new().unwrap();
    let temporary = sandbox.path().join("taken.tmp");
    let target = sandbox.path().join("config.toml");
    fs::write(&temporary, "someone else").unwrap();

    assert!(write_then_move(&temporary, &target, |_| Ok(())).is_err());

    assert_eq!(fs::read_to_string(&temporary).unwrap(), "someone else");
    assert!(!target.exists());
}
