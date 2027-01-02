use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use super::fixtures::Workshop;
use crate::journal::Outcome;
use crate::safety::System;
use crate::safety::tests::browser_caches::CHROME;
use crate::safety::tests::browser_names::{
    FILES_OF_A_CHROMIUM_PROFILE, FILES_OF_A_FIREFOX_PROFILE,
};
use crate::safety::tests::fixtures::link_to_folder;
use crate::safety::tests::open_caches::{choose_profiles, list_openings};

fn read_files(folder: &Path, files: &mut BTreeMap<PathBuf, Vec<u8>>) {
    for entry in fs::read_dir(folder).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            read_files(&path, files);
        } else {
            files.insert(path.clone(), fs::read(&path).unwrap());
        }
    }
}

fn write_precious_files(workshop: &Workshop, folder: &str, names: &[&str]) {
    for name in names {
        let file = workshop.home.create_file(&format!("{folder}/{name}"));
        fs::write(file, format!("only copy of {folder}/{name}")).unwrap();
    }
}

#[test]
fn the_files_beside_the_caches_of_a_browser_keep_their_bytes() {
    let mut workshop = Workshop::new();
    let mut caches = Vec::new();
    for (row, opening) in list_openings(System::CURRENT) {
        for profile in choose_profiles(&opening) {
            let cache = opening.replace('*', profile);
            let (folder, _) = cache.rsplit_once('/').unwrap();
            for folder in [folder, row.profiles] {
                write_precious_files(&workshop, folder, FILES_OF_A_CHROMIUM_PROFILE);
                write_precious_files(&workshop, folder, FILES_OF_A_FIREFOX_PROFILE);
            }
            if !caches.contains(&cache) {
                caches.push(cache);
            }
        }
    }
    let mut before = BTreeMap::new();
    read_files(&workshop.home.dirs.home, &mut before);
    for cache in &caches {
        workshop.home.create_large_file(&format!("{cache}/index"));
        workshop
            .home
            .create_large_file(&format!("{cache}/deep/entry"));
        let folder = workshop.home.path(cache);
        workshop.add_folder(cache, &folder);
    }

    let applied = workshop.apply_everything();

    for cache in &caches {
        assert_eq!(*applied.outcome(cache), Outcome::Removed, "{cache}");
        assert!(!workshop.home.path(cache).exists(), "{cache}");
    }
    let mut after = BTreeMap::new();
    read_files(&workshop.home.dirs.home, &mut after);
    after.retain(|file, _| !file.starts_with(&workshop.home.dirs.state));
    assert!(before.len() > 100);
    assert_eq!(before, after);
}

#[test]
fn a_link_named_cache_is_removed_as_a_link() {
    let mut workshop = Workshop::new();
    let letter = workshop.home.create_file("Documents/letter");
    let cookies = workshop
        .home
        .create_file(&format!("{CHROME}/Default/Cookies"));
    let link = workshop.home.path(&format!("{CHROME}/Default/Cache"));
    link_to_folder(letter.parent().unwrap(), &link);
    workshop.add_folder("link", &link);

    let applied = workshop.apply_everything();

    assert_eq!(*applied.outcome("link"), Outcome::Removed);
    assert!(fs::symlink_metadata(&link).is_err());
    assert_eq!(fs::read(letter).unwrap(), b"content");
    assert_eq!(fs::read(cookies).unwrap(), b"content");
}

#[test]
fn a_profile_is_left_alone_even_when_it_is_asked_for() {
    let mut workshop = Workshop::new();
    let cookies = workshop
        .home
        .create_file(&format!("{CHROME}/Default/Cookies"));
    let secret = format!("{CHROME}/Default/Cache/deep/.ssh/key");
    let secret = workshop.home.create_file(&secret);
    for refused in ["Default", "Default/Cache"] {
        let folder = workshop.home.path(&format!("{CHROME}/{refused}"));
        workshop.add_folder(refused, &folder);
    }
    workshop.plan.items.reverse();

    let applied = workshop.apply_everything();

    assert_eq!(applied.report.removed, 0);
    assert!(cookies.exists() && secret.exists());
}
