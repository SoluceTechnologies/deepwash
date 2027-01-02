use std::ffi::OsString;
use std::fs;
use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};

use crate::exec::trash::linux::choose_trash;
use crate::safety::tests::fixtures::TemporaryHome;

fn choose(
    home: &Path,
    account_home: Option<&Path>,
    moved_to: Option<&Path>,
) -> Result<PathBuf, String> {
    choose_trash(home, account_home, &|name| {
        let folder = moved_to.filter(|_| name == "XDG_DATA_HOME");
        folder.map(OsString::from)
    })
}

#[test]
fn the_trash_is_the_one_of_the_data_folder() {
    let home = TemporaryHome::new();
    let own = &home.dirs.home;
    let usual = own.join(".local/share/Trash");
    assert_eq!(choose(own, None, None), Ok(usual.clone()));
    for (moved_to, expected) in [
        (own.join(".data"), own.join(".data/Trash")),
        (own.join(".local/share"), usual.clone()),
        (
            home.outer_folder().join("disk"),
            fs::canonicalize(home.outer_folder())
                .unwrap()
                .join("disk/Trash"),
        ),
        (PathBuf::from("data"), usual.clone()),
        (PathBuf::new(), usual.clone()),
    ] {
        let found = choose(own, Some(own), Some(&moved_to));
        assert_eq!(found, Ok(expected), "{}", moved_to.display());
    }
}

#[test]
fn a_trash_below_the_folder_of_a_snap_or_flatpak_program_is_never_used() {
    let home = TemporaryHome::new();
    let own = &home.dirs.home;
    let usual = own.join(".local/share/Trash");
    let linked = own.join(".linked");
    home.create_folder("snap/code/180/.local/share");
    symlink(own.join("snap/code/180/.local/share"), &linked).unwrap();
    for moved_to in [
        own.join("snap/code/180/.local/share"),
        own.join(".var/app/org.example.Editor/data"),
        linked,
    ] {
        let found = choose(own, Some(own), Some(&moved_to));
        assert_eq!(found, Ok(usual.clone()), "{}", moved_to.display());
    }
    for below in ["snap/code/180", ".var/app/org.example.Editor"] {
        let home_of_the_program = home.create_folder(below);
        let reason = choose(&home_of_the_program, Some(own), None).unwrap_err();
        assert!(reason.contains("Snap or Flatpak"), "{reason}");
    }
}

#[test]
fn a_data_folder_that_deepwash_does_not_trust_takes_nothing_and_is_named() {
    let home = TemporaryHome::new();
    let own = &home.dirs.home;
    for moved_to in [
        own.join("xdg/data"),
        own.join("Documents"),
        own.join(".config/data"),
        own.join(".config"),
        own.clone(),
        PathBuf::from("/"),
    ] {
        let reason = choose(own, Some(own), Some(&moved_to)).unwrap_err();
        let named = format!("XDG_DATA_HOME leads to '{}'", moved_to.display());
        assert!(reason.contains(&named), "{reason}");
    }
}
