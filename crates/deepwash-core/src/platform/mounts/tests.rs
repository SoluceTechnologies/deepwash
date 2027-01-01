use std::path::Path;

use super::{Mount, Mounts};

fn mounts(entries: &[&str]) -> Mounts {
    let mounts = entries.iter().map(Mount::on_a_local_disk);
    Mounts::from_entries(mounts.collect()).unwrap()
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
fn only_a_mount_point_that_is_remote_counts_as_remote() {
    let server = Mount {
        path: "/work/server".into(),
        is_known_as_remote: true,
    };
    let local = ["/", "/work/disk"].map(Mount::on_a_local_disk);
    let mounts = Mounts::from_entries(local.into_iter().chain([server]).collect()).unwrap();
    assert!(mounts.is_known_as_remote(Path::new("/work/server")));
    assert!(!mounts.is_known_as_remote(Path::new("/work/disk")));
    assert!(!mounts.is_known_as_remote(Path::new("/work")));
}

#[test]
fn last_mount_wins_when_several_share_a_folder() {
    let automount = Mount {
        path: "/work".into(),
        is_known_as_remote: true,
    };
    let disk = Mount::on_a_local_disk("/work");
    let mounts = Mounts::from_entries(vec![automount, disk]).unwrap();
    assert!(!mounts.is_known_as_remote(Path::new("/work")));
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
