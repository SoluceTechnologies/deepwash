use std::sync::Mutex;

use tempfile::TempDir;

use super::fixtures::{
    discover_everything, enter, link_to_folder, list_folder_names, start_walker, without_context,
    write_file,
};
use crate::model::CancelToken;
use crate::scan::{FolderContext, NextFolders};

impl FolderContext for String {}

#[test]
fn only_chosen_folders_are_entered() {
    let sandbox = TempDir::new().unwrap();
    let root = sandbox.path();
    write_file(&root.join("chosen/inner/file"), 10);
    write_file(&root.join("ignored/inner/file"), 10);
    write_file(&root.join("plain-file"), 10);
    link_to_folder(&root.join("ignored"), &root.join("link"));
    let visited = Mutex::new(Vec::new());

    let discovery = start_walker().discover(
        without_context(&[root.to_path_buf()]),
        &CancelToken::new(),
        &|folder, listing, ()| {
            visited
                .lock()
                .unwrap()
                .push((folder.to_path_buf(), listing.len()));
            let names = ["chosen", "chosen", "link", "plain-file", "missing", ".."];
            enter(names.map(Into::into).to_vec())
        },
    );

    let expected = [(root.to_path_buf(), 4), (root.join("chosen"), 1)];
    assert_eq!(visited.into_inner().unwrap(), expected);
    assert!(discovery.unreadable_folders.is_empty());
}

#[test]
fn overlapping_roots_visit_each_folder_once() {
    let sandbox = TempDir::new().unwrap();
    let root = sandbox.path().to_path_buf();
    write_file(&root.join("nested/inner/file"), 10);
    let nested = root.join("nested");

    let roots = [root.clone(), nested.clone(), root.clone()];
    let (_, visited) = discover_everything(&start_walker(), &roots);

    assert_eq!(visited, [root, nested.clone(), nested.join("inner")]);
}

#[test]
fn root_that_cannot_be_listed_is_counted_and_never_shown_as_empty() {
    let sandbox = TempDir::new().unwrap();
    let missing = sandbox.path().join("missing");
    let (discovery, visited) = discover_everything(&start_walker(), &[missing]);
    assert_eq!(discovery.unreadable_folders.len(), 1);
    assert!(visited.is_empty());
}

#[test]
fn a_folder_hands_its_context_to_its_subfolders_only() {
    let sandbox = TempDir::new().unwrap();
    let root = sandbox.path();
    write_file(&root.join("left/inner/file"), 1);
    write_file(&root.join("right/file"), 1);
    let received = Mutex::new(Vec::new());

    start_walker().discover(
        vec![(root.to_path_buf(), "start".to_string())],
        &CancelToken::new(),
        &|folder, listing, context| {
            let name = folder.file_name().unwrap().to_string_lossy();
            received.lock().unwrap().push(context.clone());
            NextFolders {
                names: list_folder_names(listing),
                context: if folder == root {
                    context.clone()
                } else {
                    format!("{context}/{name}")
                },
            }
        },
    );

    let mut received = received.into_inner().unwrap();
    received.sort();
    assert_eq!(received, ["start", "start", "start", "start/left"]);
}
