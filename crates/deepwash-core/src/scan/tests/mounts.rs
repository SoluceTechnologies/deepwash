use std::sync::Arc;

use tempfile::TempDir;

use super::fixtures::{
    assert_complete, discover_everything, enter, start_walker_with_mounts, sum_allocated,
    without_context, write_file,
};
use crate::model::CancelToken;
use crate::platform::questions::WatchedPlace;
use crate::platform::{Mount, Mounts};
use crate::scan::Walker;

#[test]
fn folder_that_is_a_mount_point_is_neither_entered_nor_counted() {
    let sandbox = TempDir::new().unwrap();
    let root = sandbox.path();
    let (nested, mounted) = (root.join("nested"), root.join("nested/mounted"));
    let sibling = nested.join("mounted-sibling");
    write_file(&mounted.join("file"), 10_000);
    write_file(&sibling, 10_000);

    let walker = start_walker_with_mounts(&[&mounted]);
    let measured = walker.measure(root, &CancelToken::new());

    assert_complete(measured.size, sum_allocated(&[root, &nested, &sibling]));
    assert_eq!(measured.entries, 2);
    assert_eq!(measured.unreadable_folders, 0);

    let (_, visited) = discover_everything(&walker, &[root.to_path_buf()]);
    assert_eq!(visited, [root.to_path_buf(), nested]);
}

#[test]
fn starting_folder_may_be_a_mount_point_but_mounts_below_it_are_left_out() {
    let sandbox = TempDir::new().unwrap();
    let root = sandbox.path();
    let (file, inner) = (root.join("file"), root.join("inner"));
    write_file(&file, 10_000);
    write_file(&inner.join("file"), 10_000);

    let walker = start_walker_with_mounts(&[root, &inner]);
    let measured = walker.measure(root, &CancelToken::new());

    assert_complete(measured.size, sum_allocated(&[root, &file]));
    assert_eq!(measured.entries, 1);

    let (_, visited) = discover_everything(&walker, &[root.to_path_buf()]);
    assert_eq!(visited, [root.to_path_buf()]);
}

#[test]
fn a_server_is_never_asked_by_any_walk_and_a_disk_never_by_measure() {
    let sandbox = TempDir::new().unwrap();
    let root = sandbox.path();
    let mounted = root.join("nested/mounted");
    write_file(&mounted.join("file"), 10_000);
    write_file(&root.join("nested/beside/file"), 10_000);
    let watched = WatchedPlace::start(&mounted);

    for mount in [Mount::on_a_local_disk, Mount::on_a_server] {
        let mounts = vec![Mount::on_a_local_disk("/"), mount(mounted.clone())];
        let mounts = Arc::new(Mounts::from_entries(mounts).unwrap());
        let walker = Walker::new(Some(4), mounts).unwrap();
        let measured = walker.measure(root, &CancelToken::new());
        watched.assert_never_asked();
        assert_eq!((measured.entries, measured.unreadable_folders), (3, 0));
    }

    let mounts = vec![Mount::on_a_local_disk("/"), Mount::on_a_server(&mounted)];
    let mounts = Arc::new(Mounts::from_entries(mounts).unwrap());
    let walker = Walker::new(Some(4), mounts).unwrap();
    let (discovery, visited) = discover_everything(&walker, &[root.to_path_buf()]);
    watched.assert_never_asked();
    assert!(discovery.unreadable_folders.is_empty());
    assert_eq!(visited.len(), 3);
}

#[test]
fn a_mount_is_shown_by_its_name_alone_and_noted_when_it_is_chosen() {
    let sandbox = TempDir::new().unwrap();
    let root = sandbox.path().to_path_buf();
    for name in ["chosen", "other"] {
        write_file(&root.join(name).join("file"), 10);
    }
    let mounted = ["chosen", "other"].map(|name| root.join(name));
    let walker = start_walker_with_mounts(&[&mounted[0], &mounted[1]]);

    let discovery = walker.discover(
        without_context(std::slice::from_ref(&root)),
        &CancelToken::new(),
        &|folder, listing, ()| {
            assert_eq!(folder, root);
            let mut names: Vec<_> = listing.iter().map(|entry| entry.name.clone()).collect();
            names.sort();
            assert_eq!(names, ["chosen", "other"]);
            enter(vec!["chosen".into()])
        },
    );

    assert!(discovery.mounts_left_out.contains(&mounted[0]));
    let is_other_noted = discovery.mounts_left_out.contains(&mounted[1]);
    assert_eq!(is_other_noted, cfg!(windows));
}
