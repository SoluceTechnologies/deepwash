use std::path::{Path, PathBuf};

use super::{Mount, MountedThere, Mounts};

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
    let server = Mount::on_a_server("/work/server");
    let local = ["/", "/work/disk"].map(Mount::on_a_local_disk);
    let mounts = Mounts::from_entries(local.into_iter().chain([server]).collect()).unwrap();
    assert!(mounts.is_known_as_remote(Path::new("/work/server")));
    assert!(!mounts.is_known_as_remote(Path::new("/work/disk")));
    assert!(!mounts.is_known_as_remote(Path::new("/work")));
}

#[test]
fn last_mount_wins_when_several_share_a_folder() {
    let automount = Mount::on_a_server("/work");
    let disk = Mount::on_a_local_disk("/work");
    let mounts = Mounts::from_entries(vec![automount, disk]).unwrap();
    assert!(!mounts.is_known_as_remote(Path::new("/work")));
}

#[test]
fn a_remote_mount_is_found_around_a_path_unless_the_start_is_in_it() {
    let remote = Mount::on_a_server;
    let disk = Mount::on_a_local_disk("/home/me/disk");
    let mounts = vec![
        Mount::on_a_local_disk("/"),
        remote("/home/me/server"),
        disk,
        remote("/net"),
    ];
    let mounts = Mounts::from_entries(mounts).unwrap();
    let home = Path::new("/home/me");
    let find = |path: &str, start: &Path| {
        let found = mounts.find_remote_around(Path::new(path), start);
        found.map(Path::to_path_buf)
    };
    let server = Some("/home/me/server".into());
    assert_eq!(find("/home/me/server", home), server);
    assert_eq!(find("/home/me/server/deep/file", home), server);
    for near in ["/home/me", "/home/me/disk/file", "/home/me/servers", "/var"] {
        assert_eq!(find(near, home), None, "{near}");
    }
    assert_eq!(find("/net/me/file", Path::new("/net/me")), None);
}

#[test]
fn an_automount_counts_only_where_nothing_is_mounted_yet() {
    let automount = Mount {
        is_automount: true,
        ..Mount::on_a_server("/misc")
    };
    let mounts = vec![
        Mount::on_a_local_disk("/"),
        automount,
        Mount::on_a_local_disk("/misc/disk"),
        Mount::on_a_server("/misc/server"),
    ];
    let mounts = Mounts::from_entries(mounts).unwrap();
    let find = |path: &str| mounts.find_remote_around(Path::new(path), Path::new("/home/me"));
    assert_eq!(find("/misc/disk/file"), None);
    assert_eq!(find("/misc/other"), Some(Path::new("/misc")));
    assert_eq!(find("/misc/server/file"), Some(Path::new("/misc/server")));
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
