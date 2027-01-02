use std::fs;
use std::path::{Path, PathBuf};

use super::fixtures::{GateOptions, TemporaryHome, link_to_folder};
use super::random_paths::RandomNumbers;
use crate::model::Target;

const ENTRIES: usize = 400;

fn grow_tree(home: &TemporaryHome) -> Vec<PathBuf> {
    let mut numbers = RandomNumbers::start_from(11);
    let mut folders = vec![home.dirs.home.clone()];
    let names = ["app", "target", "kept", ".ssh", ".aws", "link", "deep"];
    let mut paths = Vec::new();
    for _ in 0..ENTRIES {
        let parent = numbers.pick(&folders).clone();
        let path = parent.join(numbers.pick(&names));
        if path.components().count() > home.dirs.home.components().count() + 7 {
            continue;
        }
        if path.ends_with("link") {
            if fs::symlink_metadata(&path).is_err() {
                link_to_folder(numbers.pick(&folders).as_path(), &path);
            }
        } else {
            fs::create_dir_all(&path).unwrap();
        }
        folders.push(path.clone());
        paths.push(path);
    }
    paths
}

fn goes_through_a_secret(path: &Path) -> bool {
    let has_secret_name = path.iter().any(|name| name == ".ssh" || name == ".aws");
    has_secret_name
        || path
            .ancestors()
            .skip(1)
            .filter_map(|folder| fs::read_link(folder).ok())
            .any(|target| goes_through_a_secret(&target))
}

#[test]
fn whatever_the_tree_nothing_protected_or_kept_is_cleared() {
    let home = TemporaryHome::new();
    let paths = grow_tree(&home);
    let kept = home.create_folder("app/kept");
    let gate = home.build_gate(GateOptions {
        keep: vec![kept.clone()],
        ..GateOptions::default()
    });
    let mut cleared_paths = 0;
    let mut paths_through_a_link = 0;
    for path in paths {
        let Ok(cleared) = gate.check(&home.describe(&path)) else {
            continue;
        };
        let Target::Path { path: real, .. } = cleared.target() else {
            panic!("a path was expected");
        };
        cleared_paths += 1;
        paths_through_a_link += usize::from(*real != path);
        assert!(!goes_through_a_secret(&path), "{}", path.display());
        let relative = real.strip_prefix(&home.dirs.home).unwrap();
        assert!(relative.components().count() > 1, "{}", real.display());
        assert!(!relative.iter().any(|name| name == ".ssh" || name == ".aws"));
        assert!(!real.starts_with(&kept) && !kept.starts_with(real));
        let parent = real.parent().unwrap();
        assert_eq!(
            fs::canonicalize(parent).unwrap(),
            fs::canonicalize(&home.dirs.home)
                .unwrap()
                .join(relative.parent().unwrap())
        );
    }
    assert!(cleared_paths > 20, "{cleared_paths}");
    assert!(paths_through_a_link > 10, "{paths_through_a_link}");
}
