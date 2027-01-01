use std::fs;
use std::path::Path;

use tempfile::TempDir;

use super::fixtures::{explore_with, find_folder, start_walker_beside};
use crate::model::Size;
use crate::platform::resolve_path;
use crate::scan::tests::fixtures::start_walker;
use crate::scan::{EntryKind, Exploration, FolderEntry, FolderState, OpenedFolder, Tree, Walker};

fn create(root: &Path, files: &[&str]) {
    for file in files {
        let file = root.join(file);
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(file, vec![1; 20_000]).unwrap();
    }
}

fn open(walker: &Walker, tree: &Tree, folder: &str) -> OpenedFolder {
    let folder = if folder.is_empty() {
        tree.root()
    } else {
        find_folder(tree, folder)
    };
    walker
        .list_entries(&tree.find_path(folder))
        .join(tree, folder)
}

fn find<'opened>(opened: &'opened OpenedFolder, name: &str) -> &'opened FolderEntry {
    let mut entries = opened.entries.iter();
    let entry = entries.find(|entry| entry.name == name);
    entry.unwrap_or_else(|| panic!("no {name} in {opened:?}"))
}

fn start() -> (TempDir, std::path::PathBuf) {
    let folder = TempDir::new().unwrap();
    let root = resolve_path(folder.path()).unwrap();
    (folder, root)
}

#[test]
fn an_opened_folder_holds_its_subfolders_with_totals_and_its_files() {
    let (_folder, root) = start();
    create(&root, &["a/one", "a/deep/two", "b/three", "four"]);
    let walker = start_walker();
    let (tree, _) = explore_with(&walker, &root);
    let opened = open(&walker, &tree, "");
    assert_eq!(opened.path, root);
    assert_eq!(opened.entries.len(), 3);
    assert!(opened.problem.is_none());
    let folder = find(&opened, "a");
    assert_eq!(folder.kind, EntryKind::Folder(FolderState::Read));
    assert_eq!(folder.size, tree.read(find_folder(&tree, "a")).size);
    assert_eq!(
        (folder.files, folder.id),
        (2, Some(find_folder(&tree, "a")))
    );
    let file = find(&opened, "four");
    assert_eq!(file.kind, EntryKind::File);
    assert!(matches!(file.size, Size::Exact(20_000..)), "{file:?}");
    assert_eq!(file.newest, file.shown.as_ref().map(|shown| shown.modified));
    assert!(opened.entries.iter().all(|entry| entry.shown.is_some()));
}

#[test]
fn what_was_made_after_the_walk_says_so_and_what_went_is_not_listed() {
    let (_folder, root) = start();
    create(&root, &["stays/one", "goes/two"]);
    let walker = start_walker();
    let (tree, _) = explore_with(&walker, &root);
    fs::rename(root.join("goes"), root.join("new")).unwrap();
    let opened = open(&walker, &tree, "");
    assert_eq!(opened.entries.len(), 2);
    let new = find(&opened, "new");
    assert_eq!(
        (new.kind, new.size),
        (EntryKind::FolderNotWalked, Size::Unknown)
    );
    assert!(new.id.is_none());
    find(&opened, "stays");
}

#[test]
fn a_mounted_folder_is_listed_without_being_asked_for_its_details() {
    let (_folder, root) = start();
    create(&root, &["mounted/one", "remote/two", "three"]);
    let mounted = root.join("mounted");
    let remote = root.join("remote");
    let walker = start_walker_beside(&[(&mounted, false), (&remote, true)]);
    let (tree, _) = explore_with(&walker, &root);
    let opened = open(&walker, &tree, "");
    for (name, is_remote) in [("mounted", false), ("remote", true)] {
        let entry = find(&opened, name);
        let state = FolderState::MountPoint { is_remote };
        assert_eq!(entry.kind, EntryKind::Folder(state));
        assert_eq!((entry.size, &entry.shown), (Size::Unknown, &None));
    }
}

#[cfg(unix)]
#[test]
fn a_link_keeps_its_own_size_and_is_no_folder() {
    let (_folder, root) = start();
    create(&root, &["a/one"]);
    std::os::unix::fs::symlink(root.join("a"), root.join("link")).unwrap();
    let walker = start_walker();
    let (tree, _) = explore_with(&walker, &root);
    let opened = open(&walker, &tree, "");
    assert_eq!(find(&opened, "link").kind, EntryKind::Link);
    assert!(find(&opened, "link").size.known_bytes() < 20_000);
}

#[test]
fn a_folder_that_went_keeps_what_the_walk_knew_and_tells_the_problem() {
    let (_folder, root) = start();
    create(&root, &["a/deep/one", "a/two"]);
    let walker = start_walker();
    let (tree, _) = explore_with(&walker, &root);
    fs::rename(root.join("a"), root.join("b")).unwrap();
    let opened = open(&walker, &tree, "a");
    assert!(opened.problem.is_some());
    assert_eq!(opened.entries.len(), 1);
    assert!(find(&opened, "deep").shown.is_none());
}

#[test]
fn a_folder_is_found_again_by_its_path_or_by_the_nearest_one_above() {
    let (_folder, root) = start();
    create(&root, &["a/deep/one"]);
    let (tree, _) = explore_with(&start_walker(), &root);
    let deep = find_folder(&tree, "a/deep");
    assert_eq!(tree.find_nearest(&root.join("a/deep")), deep);
    assert_eq!(tree.find_nearest(&root.join("a/deep/gone/too")), deep);
    assert_eq!(tree.find_nearest(&root.join("other")), tree.root());
    assert_eq!(tree.find_nearest(Path::new("elsewhere")), tree.root());
    assert_eq!(tree.find_nearest(&root), tree.root());
}

#[test]
fn an_exploration_starts_only_at_a_folder_that_can_be_read() {
    let (_folder, root) = start();
    create(&root, &["a/one"]);
    assert!(Exploration::open(&root.join("a/one")).is_err());
    assert!(Exploration::open(&root.join("missing")).is_err());
    let around = root.join("a").join("..").join("a");
    let tree = Exploration::open(&around).unwrap().share_tree();
    assert_eq!(tree.find_path(tree.root()), root.join("a"));
}
