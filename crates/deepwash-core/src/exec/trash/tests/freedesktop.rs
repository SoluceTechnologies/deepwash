use std::ffi::{OsStr, OsString};
use std::fs;
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::{MetadataExt, symlink};
use std::time::SystemTime;

use super::fixtures::Scene;
use crate::platform::{metadata, write_local_time};

#[test]
fn the_file_and_its_note_follow_the_freedesktop_rules() {
    let scene = Scene::new();
    let identity = metadata(&scene.file).unwrap().identity;
    let before = write_local_time(SystemTime::now()).unwrap();
    let place = scene.take(&scene.file).unwrap();
    let after = write_local_time(SystemTime::now()).unwrap();
    assert_eq!(place, scene.place.join("files/setup.pkg"));
    assert_eq!(metadata(&place).unwrap().identity, identity);
    assert!(!scene.file.exists());
    let note = scene.read_note("setup.pkg");
    let lines: Vec<&str> = note.lines().collect();
    assert_eq!(lines[0], "[Trash Info]");
    assert_eq!(lines[1], format!("Path={}", scene.file.display()));
    let date = lines[2].strip_prefix("DeletionDate=").unwrap();
    assert!((before.as_str()..=after.as_str()).contains(&date), "{date}");
    for folder in ["", "files", "info"] {
        let mode = fs::metadata(scene.place.join(folder)).unwrap().mode();
        assert_eq!(mode & 0o777, 0o700, "{folder}");
    }
    assert_eq!(scene.list(""), ["files", "info"]);
}

#[test]
fn a_folder_goes_whole_and_a_link_goes_as_a_link() {
    let scene = Scene::new();
    let folder = scene.file.parent().unwrap();
    let link = scene.home.path("Downloads/link");
    symlink(folder, &link).unwrap();
    let moved_link = scene.take(&link).unwrap();
    assert!(fs::symlink_metadata(&moved_link).unwrap().is_symlink());
    assert!(scene.file.exists());
    let moved = scene.take(folder).unwrap();
    assert_eq!(
        fs::read_to_string(moved.join("setup.pkg")).unwrap(),
        "content"
    );
    assert_eq!(scene.list("info"), ["link.trashinfo", "old.trashinfo"]);
}

#[test]
fn a_taken_name_gets_a_number_and_overwrites_nothing() {
    let scene = Scene::new();
    scene.make_trash();
    let earlier = scene.place.join("files/setup.pkg");
    fs::write(&earlier, "without a note").unwrap();
    let lonely_note = scene.place.join("info/setup.pkg.2.trashinfo");
    fs::write(&lonely_note, "without a file").unwrap();
    let hidden_link = scene.place.join("info/setup.pkg.3.trashinfo");
    symlink(scene.home.path("Downloads/made-by-a-link"), &hidden_link).unwrap();
    let place = scene.take(&scene.file).unwrap();
    assert_eq!(place, scene.place.join("files/setup.pkg.4"));
    assert_eq!(fs::read_to_string(&place).unwrap(), "content");
    assert_eq!(fs::read_to_string(&earlier).unwrap(), "without a note");
    assert_eq!(fs::read_to_string(&lonely_note).unwrap(), "without a file");
    assert!(!scene.home.path("Downloads/made-by-a-link").exists());
    assert_eq!(scene.list("files"), ["setup.pkg", "setup.pkg.4"]);
    let notes = [2, 3, 4].map(|number| OsString::from(format!("setup.pkg.{number}.trashinfo")));
    assert_eq!(scene.list("info"), notes);
}

#[test]
fn a_name_with_invalid_unicode_comes_back_the_same() {
    let scene = Scene::new();
    let name = OsStr::from_bytes(b"caf\xe9 100%");
    let file = scene.file.with_file_name(name);
    fs::rename(&scene.file, &file).unwrap();
    let place = scene.take(&file).unwrap();
    assert_eq!(place.file_name(), Some(name));
    let mut note = name.to_os_string();
    note.push(".trashinfo");
    assert_eq!(scene.list("info"), [note.clone()]);
    let note = fs::read_to_string(scene.place.join("info").join(note)).unwrap();
    assert!(note.contains("/old/caf%E9%20100%25\n"), "{note}");
}
