use std::path::{Path, PathBuf};

use super::{MountedThere, Mounts};

fn mounts(entries: &[&str]) -> Mounts {
    Mounts::from_entries(entries.iter().map(PathBuf::from).collect()).unwrap()
}

#[test]
fn mount_at_the_path_or_inside_it_is_found() {
    let mounts = mounts(&["/", "/work/project/data"]);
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
    let mounts = mounts(&["/", "/work"]);
    assert_eq!(mounts.at_or_below(Path::new("/work/project")), None);
}

#[test]
fn sibling_with_the_same_beginning_is_not_inside() {
    let mounts = mounts(&["/", "/work/data-old", "/work/data2"]);
    assert_eq!(mounts.at_or_below(Path::new("/work/data")), None);
}

#[test]
fn mount_inside_is_found_among_similar_siblings() {
    let mounts = mounts(&[
        "/",
        "/work/data-old",
        "/work/data.d",
        "/work/data/deep/mount",
    ]);
    assert_eq!(
        mounts.at_or_below(Path::new("/work/data")),
        Some(Path::new("/work/data/deep/mount"))
    );
}

#[test]
fn mount_at_the_path_itself_is_not_below_it() {
    let mounts = mounts(&["/", "/work", "/work/data/deep"]);
    assert!(mounts.has_mount_below(Path::new("/")));
    assert!(mounts.has_mount_below(Path::new("/work")));
    assert!(mounts.has_mount_below(Path::new("/work/data")));
    assert!(!mounts.has_mount_below(Path::new("/work/data/deep")));
    assert!(!mounts.has_mount_below(Path::new("/work/dat")));
}

#[test]
fn only_the_exact_path_of_a_mount_is_a_mount_point() {
    let mounts = mounts(&["/", "/work/data"]);
    assert!(mounts.is_mount_point(Path::new("/work/data")));
    assert!(!mounts.is_mount_point(Path::new("/work")));
    assert!(!mounts.is_mount_point(Path::new("/work/data/file")));
}

#[test]
fn empty_table_is_refused() {
    assert!(Mounts::from_entries(Vec::<PathBuf>::new()).is_err());
}

#[test]
fn load_finds_mounts_of_this_machine() {
    let temporary_folder = std::env::temp_dir();
    let root = temporary_folder.ancestors().last().unwrap();
    assert!(Mounts::load().unwrap().at_or_below(root).is_some());
}

#[test]
fn a_system_that_does_not_tell_what_a_mount_shows_is_not_trusted() {
    let mounts = mounts(&["/", "/work/data"]);
    for (place, expected) in [
        ("/work/data", MountedThere::Unknown),
        ("/work", MountedThere::Nothing),
    ] {
        let found = mounts.find_what_is_mounted_at(Path::new(place));
        assert_eq!(found, expected, "{place}");
    }
}
