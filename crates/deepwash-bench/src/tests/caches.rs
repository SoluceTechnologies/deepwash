use std::fs;
use std::path::{Path, PathBuf};

use tempfile::TempDir;

use super::tree_entries::collect_entries;
use crate::{MIN_FILES, TemporaryTree, TreeSpec, Truth, generate};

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

fn generate_with_small_files(small_files: u64) -> (TempDir, Truth) {
    let folder = TempDir::new().unwrap();
    let spec = TreeSpec {
        files: MIN_FILES,
        seed: 5,
        small_files,
    };
    let truth = generate(&folder.path().join("home"), &spec).unwrap();
    (folder, truth)
}

#[test]
fn small_files_come_on_top_in_one_more_cache_folder() {
    let (_without_folder, without) = generate_with_small_files(0);
    let (folder, with) = generate_with_small_files(70);

    let cache = PathBuf::from(".cache/uv");
    assert!(!without.caches.contains(&cache));
    let mut expected_caches = without.caches.clone();
    expected_caches.push(cache.clone());
    expected_caches.sort();
    assert_eq!(with.caches, expected_caches);

    let home = folder.path().join("home");
    let mut entries = Default::default();
    collect_entries(&home.join(&cache), &home, &mut entries);
    let sizes: Vec<u64> = entries
        .iter()
        .filter(|(_, (file_type, _))| file_type.is_file())
        .map(|(path, _)| fs::metadata(home.join(path)).unwrap().len())
        .collect();
    assert_eq!(sizes.len(), 70);
    assert!(sizes.iter().all(|size| (1000..=4000).contains(size)));
    assert!(with.entries >= without.entries + 70);
    assert!(with.allocated_bytes >= without.allocated_bytes + sizes.iter().sum::<u64>());
}
