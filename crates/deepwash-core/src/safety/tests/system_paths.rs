use std::path::{Path, PathBuf};

use super::fixtures::{TemporaryHome, describe_folder};
use crate::platform::normalize_for_comparison;
use crate::safety::Refusal;
use crate::safety::comparable_path::ComparablePath;
use crate::safety::system::System;

#[test]
fn a_system_folder_is_refused_by_the_gate() {
    let home = TemporaryHome::new();
    let (folder, root) = if cfg!(windows) {
        (r"C:\Windows\System32", r"C:\")
    } else {
        ("/usr/bin", "/")
    };
    let item = describe_folder(Path::new(folder), Path::new(root));
    assert!(matches!(
        home.open_gate().check(&item),
        Err(Refusal::Protected { .. })
    ));
}

#[test]
fn a_protected_name_directly_inside_the_item_is_refused() {
    let home = TemporaryHome::new();
    home.create_folder("projects/copy/.SSH");
    home.create_file("projects/passwords/all.kdbx");
    home.create_folder("projects/clean/ssh");
    let gate = home.open_gate();
    for relative in ["projects/copy", "projects/passwords"] {
        assert!(
            matches!(
                gate.check(&home.describe(&home.path(relative))),
                Err(Refusal::Protected { .. })
            ),
            "{relative}"
        );
    }
    let clean = home.path("projects/clean");
    assert!(gate.check(&home.describe(&clean)).is_ok());
}

#[test]
fn parent_of_protected_is_refused() {
    let home = TemporaryHome::new();
    home.create_folder(".ssh");
    let gate = home.open_gate();
    for path in [home.dirs.home.clone(), home.create_folder("own/config")] {
        let root = home.dirs.home.parent().unwrap().to_path_buf();
        assert!(
            matches!(
                gate.check(&describe_folder(&path, &root)),
                Err(Refusal::Protected { .. })
            ),
            "{}",
            path.display()
        );
    }
}

#[test]
fn own_settings_and_state_are_protected_and_the_cache_can_be_emptied() {
    let home = TemporaryHome::new();
    let gate = home.open_gate();
    let config_child = home.create_folder("own/config/deepwash/rules");
    let state_child = home.create_folder("own/state/deepwash/old");
    let cache_child = home.create_folder("own/cache/deepwash/sizes");
    let cache = home.dirs.cache.clone();
    for refused in [config_child, state_child, cache] {
        assert!(
            gate.check(&home.describe(&refused)).is_err(),
            "{}",
            refused.display()
        );
    }
    assert!(gate.check(&home.describe(&cache_child)).is_ok());
}

#[test]
fn own_folders_are_resolved_before_they_are_compared() {
    let mut home = TemporaryHome::new();
    let real = home.create_folder("dotfiles/settings/rules");
    let link = home.path("linked");
    super::fixtures::link_to_folder(&home.path("dotfiles/settings"), &link);
    home.dirs.config = link;
    let gate = home.open_gate();
    assert!(matches!(
        gate.check(&home.describe(&real)),
        Err(Refusal::Protected { .. })
    ));
}

#[test]
fn both_ways_to_compare_paths_agree() {
    let paths: &[&str] = if cfg!(windows) {
        &[
            r"\\?\C:\Users\ME",
            r"c:\users\me",
            r"\\?\UNC\S\share\x",
            r"\\s\SHARE\x",
        ]
    } else {
        &[
            "/Users/ME",
            "/users/me",
            "/System/Volumes/Data/users/me",
            "/users/you",
        ]
    };
    for left in paths {
        for right in paths {
            let compare = |path: &str| ComparablePath::new(System::CURRENT, Path::new(path));
            let normalize = |path: &str| normalize_for_comparison(&PathBuf::from(path));
            assert_eq!(
                compare(left) == compare(right),
                normalize(left) == normalize(right),
                "{left} {right}"
            );
        }
    }
}
