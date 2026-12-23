use std::path::{Path, PathBuf};

use super::{Mount, Mounts};

fn mounts(entries: &[(&str, bool)]) -> Mounts {
    let entries = entries
        .iter()
        .map(|(path, is_remote)| Mount {
            path: PathBuf::from(path),
            is_remote: *is_remote,
        })
        .collect();
    Mounts::from_entries(entries).unwrap()
}

#[test]
fn mount_at_the_path_or_inside_it_is_found() {
    let mounts = mounts(&[("/", false), ("/work/project/data", false)]);
    let expected = Some(Path::new("/work/project/data"));
    assert_eq!(
        mounts.at_or_below(Path::new("/work/project/data")),
        expected
    );
    assert_eq!(
        mounts.at_or_below(Path::new("/work/project/data/")),
        expected
    );
    assert_eq!(mounts.at_or_below(Path::new("/work")), expected);
}

#[test]
fn filesystem_containing_the_path_is_not_returned() {
    let mounts = mounts(&[("/", false), ("/work", false)]);
    assert_eq!(mounts.at_or_below(Path::new("/work/project")), None);
}

#[test]
fn sibling_with_the_same_beginning_is_not_inside() {
    let mounts = mounts(&[
        ("/", false),
        ("/work/data-old", false),
        ("/work/data2", false),
    ]);
    assert_eq!(mounts.at_or_below(Path::new("/work/data")), None);
}

#[test]
fn mount_inside_is_found_among_similar_siblings() {
    let mounts = mounts(&[
        ("/", false),
        ("/work/data-old", false),
        ("/work/data.d", false),
        ("/work/data/deep/mount", false),
    ]);
    assert_eq!(
        mounts.at_or_below(Path::new("/work/data")),
        Some(Path::new("/work/data/deep/mount"))
    );
}

#[test]
fn mount_at_the_path_itself_is_not_below_it() {
    let mounts = mounts(&[("/", false), ("/work", false), ("/work/data/deep", false)]);
    assert!(mounts.has_mount_below(Path::new("/")));
    assert!(mounts.has_mount_below(Path::new("/work")));
    assert!(mounts.has_mount_below(Path::new("/work/data")));
    assert!(!mounts.has_mount_below(Path::new("/work/data/deep")));
    assert!(!mounts.has_mount_below(Path::new("/work/dat")));
}

#[test]
fn only_the_exact_path_of_a_mount_is_a_mount_point() {
    let mounts = mounts(&[("/", false), ("/work/data", false)]);
    assert!(mounts.is_mount_point(Path::new("/work/data")));
    assert!(!mounts.is_mount_point(Path::new("/work")));
    assert!(!mounts.is_mount_point(Path::new("/work/data/file")));
}

#[test]
fn deepest_mount_decides_if_a_path_is_remote() {
    let mounts = mounts(&[("/", false), ("/network", true), ("/network/local", false)]);
    assert!(!mounts.is_remote(Path::new("/home")));
    assert!(mounts.is_remote(Path::new("/network")));
    assert!(mounts.is_remote(Path::new("/network/folder/file")));
    assert!(!mounts.is_remote(Path::new("/network/local/folder")));
    assert!(!mounts.is_remote(Path::new("/network-of-roads")));
}

#[test]
fn last_mount_wins_when_several_share_a_folder() {
    let automounted = mounts(&[("/", false), ("/work", true), ("/work", false)]);
    assert!(!automounted.is_remote(Path::new("/work/project")));
}

#[test]
fn empty_table_is_refused() {
    assert!(Mounts::from_entries(Vec::new()).is_err());
}

#[test]
fn load_finds_mounts_of_this_machine() {
    let temporary_folder = std::env::temp_dir();
    let root = temporary_folder.ancestors().last().unwrap();
    assert!(Mounts::load().unwrap().at_or_below(root).is_some());
}
