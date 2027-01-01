use std::fs;
use std::path::{Path, PathBuf};

use super::tree_entries::collect_entries;
use crate::layout::UNREADABLE_FOLDER;
use crate::{MIN_FILES, TemporaryTree};

const CHROME_CACHE: &str = ".cache/google-chrome";
const CHROME_SETTINGS: &str = ".config/google-chrome";

fn list(paths: &[&str]) -> Vec<PathBuf> {
    paths.iter().map(PathBuf::from).collect()
}

#[test]
fn the_home_holds_caches_of_each_family() {
    let tree = TemporaryTree::generate(MIN_FILES, 5).unwrap();
    let mut expected = list(&[
        ".npm/_cacache",
        ".cache/pip",
        ".cargo/registry/cache",
        ".cache/go-build",
        ".gradle/caches",
        ".cache/mozilla/firefox/k2j8x4qd.default-release/cache2",
        ".config/Slack/Cache",
        ".config/Slack/Code Cache",
        ".config/Slack/GPUCache",
        ".cache/thumbnails",
    ]);
    for profile in ["Default", "Profile 1"] {
        for (folder, name) in [
            (CHROME_CACHE, "Cache"),
            (CHROME_CACHE, "Code Cache"),
            (CHROME_SETTINGS, "GPUCache"),
            (CHROME_SETTINGS, "DawnGraphiteCache"),
            (CHROME_SETTINGS, "DawnWebGPUCache"),
        ] {
            expected.push(Path::new(folder).join(profile).join(name));
        }
    }
    expected.sort();

    assert_eq!(tree.truth.caches, expected);
    for cache in &tree.truth.caches {
        assert!(holds_a_file(&tree, cache), "{cache:?}");
    }
}

fn holds_a_file(tree: &TemporaryTree, folder: &Path) -> bool {
    let mut entries = Default::default();
    collect_entries(&tree.root().join(folder), tree.root(), &mut entries);
    entries.values().any(|(file_type, _)| file_type.is_file())
}

#[test]
fn each_cache_has_a_trap_beside_it() {
    let tree = TemporaryTree::generate(MIN_FILES, 5).unwrap();
    let traps = &tree.truth.cache_traps;
    let mut expected = list(&[
        ".npmrc",
        ".cargo/credentials.toml",
        ".gradle/gradle.properties",
        ".config/pip/pip.conf",
        ".config/go/env",
        ".mozilla/firefox/k2j8x4qd.default-release/cookies.sqlite",
        ".mozilla/firefox/k2j8x4qd.default-release/logins.json",
        ".mozilla/firefox/k2j8x4qd.default-release/key4.db",
        "Pictures/holiday.png",
    ]);
    for application in [
        ".config/google-chrome/Default",
        ".config/google-chrome/Profile 1",
        ".config/Slack",
    ] {
        for name in ["Cookies", "Local Storage/leveldb", "IndexedDB"] {
            expected.push(Path::new(application).join(name));
        }
    }
    for profile in ["Default", "Profile 1"] {
        expected.push(Path::new(CHROME_SETTINGS).join(profile).join("Login Data"));
    }
    expected.sort();

    assert_eq!(*traps, expected);
    for trap in traps {
        assert!(tree.root().join(trap).exists(), "{trap:?}");
        for cache in &tree.truth.caches {
            assert!(!trap.starts_with(cache), "{trap:?} is inside {cache:?}");
            assert!(!cache.starts_with(trap), "{cache:?} is inside {trap:?}");
        }
    }
}

fn generate_with_small_files(small_files: u64) -> TemporaryTree {
    TemporaryTree::generate_with_small_files(MIN_FILES, 5, small_files).unwrap()
}

#[test]
fn small_files_come_on_top_in_one_more_cache_folder() {
    let without = generate_with_small_files(0);
    let with = generate_with_small_files(70);

    let cache = PathBuf::from(".cache/mesa_shader_cache");
    assert!(!without.truth.caches.contains(&cache));
    let mut expected_caches = without.truth.caches.clone();
    expected_caches.push(cache.clone());
    expected_caches.sort();
    assert_eq!(with.truth.caches, expected_caches);

    let listed_files = with
        .list_entries()
        .values()
        .filter(|(file_type, _)| file_type.is_file())
        .count() as u64;
    let is_locked = cfg!(unix) && fs::read_dir(with.root().join(UNREADABLE_FOLDER)).is_err();
    assert_eq!(listed_files + u64::from(is_locked), MIN_FILES + 70);

    let mut entries = Default::default();
    collect_entries(&with.root().join(&cache), with.root(), &mut entries);
    let sizes: Vec<u64> = entries
        .iter()
        .filter(|(_, (file_type, _))| file_type.is_file())
        .map(|(path, _)| fs::metadata(with.root().join(path)).unwrap().len())
        .collect();
    assert_eq!(sizes.len(), 70);
    assert!(sizes.iter().all(|size| (1000..=4000).contains(size)));
    assert!(with.truth.entries >= without.truth.entries + 70);
    assert!(
        with.truth.allocated_bytes >= without.truth.allocated_bytes + sizes.iter().sum::<u64>()
    );
}

#[test]
fn same_seed_gives_same_tree_with_small_files() {
    let first = generate_with_small_files(70);
    let second = generate_with_small_files(70);
    assert_eq!(first.truth, second.truth);
    assert_eq!(first.list_entries(), second.list_entries());
}
