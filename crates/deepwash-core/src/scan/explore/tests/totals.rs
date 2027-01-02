use std::fs;
use std::time::{Duration, SystemTime};

use tempfile::TempDir;

use super::fixtures::{explore, find_folder, read_folder};
use crate::model::Size;
use crate::scan::FolderState;
use crate::scan::tests::fixtures::{link_to_folder, measure, sum_allocated, write_file};

#[test]
fn totals_of_subfolders_and_files_add_up_to_their_parent() {
    let sandbox = TempDir::new().unwrap();
    let root = sandbox.path();
    let (first, second, plain) = (root.join("first"), root.join("second"), root.join("plain"));
    let (two_names, own) = (first.join("two-names"), first.join("nested/own"));
    let (beside, alone) = (root.join("beside"), plain.join("alone"));
    write_file(&two_names, 300_000);
    write_file(&own, 20_000);
    write_file(&beside, 70_000);
    write_file(&alone, 5_000);
    fs::create_dir(&second).unwrap();
    fs::hard_link(&two_names, second.join("other-name")).unwrap();

    let (tree, explored) = explore(root);

    let bytes_of = |path: &str| read_folder(&tree, path).size.known_bytes();
    let whole = tree.read(tree.root());
    let nested = first.join("nested");
    let everything = [
        root, &first, &nested, &second, &plain, &two_names, &own, &beside, &alone,
    ];
    assert_eq!(whole.size, Size::Exact(sum_allocated(&everything)));
    let subfolders = bytes_of("first") + bytes_of("second") + bytes_of("plain");
    assert_eq!(
        whole.size.known_bytes(),
        sum_allocated(&[root, &beside]) + subfolders
    );
    let counted_in_second = bytes_of("second") - sum_allocated(&[&second]);
    let counted_in_first = bytes_of("first") - sum_allocated(&[&first, &nested, &own]);
    assert_eq!(
        counted_in_first + counted_in_second,
        sum_allocated(&[&two_names])
    );
    assert!(counted_in_first == 0 || counted_in_second == 0);
    assert_eq!(bytes_of("first/nested"), sum_allocated(&[&nested, &own]));
    assert_eq!(explored.entries, 9);
    assert!(explored.is_complete);
}

#[test]
fn every_folder_that_holds_a_name_of_a_shared_file_says_so() {
    for bytes in [10, 2_000_000] {
        let sandbox = TempDir::new().unwrap();
        let root = sandbox.path();
        let file = root.join("around/first/file");
        write_file(&file, bytes);
        write_file(&root.join("plain/file"), bytes);
        fs::create_dir(root.join("second")).unwrap();
        fs::hard_link(&file, root.join("second/other-name")).unwrap();

        let (tree, _) = explore(root);

        for folder in ["around/first", "around", "second"] {
            assert!(read_folder(&tree, folder).holds_shared_files, "{folder}");
        }
        assert!(tree.read(tree.root()).holds_shared_files);
        assert!(!read_folder(&tree, "plain").holds_shared_files);
    }
}

#[test]
fn a_file_with_a_name_outside_still_takes_its_space() {
    let sandbox = TempDir::new().unwrap();
    let root = sandbox.path().join("explored");
    write_file(&root.join("file"), 2_000_000);
    fs::hard_link(root.join("file"), sandbox.path().join("outside")).unwrap();

    let (tree, _) = explore(&root);

    let measured = measure(&root);
    assert!(measured.shared_bytes > 0);
    assert_eq!(
        tree.read(tree.root()).size,
        Size::Exact(measured.size.known_bytes() + measured.shared_bytes)
    );
}

#[test]
fn a_link_is_counted_and_not_followed() {
    let sandbox = TempDir::new().unwrap();
    let outside = sandbox.path().join("outside");
    write_file(&outside.join("large"), 1_000_000);
    let root = sandbox.path().join("explored");
    fs::create_dir(&root).unwrap();
    let link = root.join("link");
    link_to_folder(&outside, &link);

    let (tree, explored) = explore(&root);

    let whole = tree.read(tree.root());
    assert_eq!(whole.size, Size::Exact(sum_allocated(&[&root, &link])));
    assert_eq!((whole.files, explored.entries), (1, 1));
    assert_eq!(whole.newest, None);
    assert!(tree.list_subfolders(tree.root()).is_empty());
    assert!(explored.largest.is_empty());

    let (tree, explored) = explore(&link);
    assert_eq!(tree.read(tree.root()).state, FolderState::Unreadable);
    assert_eq!(explored.entries, 0);
}

#[test]
fn files_and_newest_date_include_everything_below() {
    let sandbox = TempDir::new().unwrap();
    let root = sandbox.path();
    let latest = SystemTime::UNIX_EPOCH + Duration::from_nanos(1_700_000_000_123_456_700);
    let before_1970 = SystemTime::UNIX_EPOCH - Duration::from_secs(1_000);
    for (name, modified) in [
        ("top", latest - Duration::from_secs(50)),
        ("a/old", latest - Duration::from_secs(500)),
        ("a/deep/latest", latest),
        ("ancient/file", before_1970),
    ] {
        let path = root.join(name);
        write_file(&path, 10);
        let file = fs::File::options().write(true).open(&path).unwrap();
        file.set_modified(modified).unwrap();
    }
    fs::create_dir(root.join("empty")).unwrap();

    let (tree, _) = explore(root);

    let whole = tree.read(tree.root());
    assert_eq!((whole.files, whole.newest), (4, Some(latest)));
    let folder = read_folder(&tree, "a");
    assert_eq!((folder.files, folder.newest), (2, Some(latest)));
    assert_eq!(read_folder(&tree, "ancient").newest, Some(before_1970));
    let empty = read_folder(&tree, "empty");
    assert_eq!((empty.files, empty.newest), (0, None));
    assert_eq!(empty.state, FolderState::Read);
    assert!(tree.list_subfolders(find_folder(&tree, "empty")).is_empty());
}
