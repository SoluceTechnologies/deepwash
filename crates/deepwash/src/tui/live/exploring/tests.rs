use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use deepwash_core::model::CancelToken;
use deepwash_core::platform::Mounts;
use deepwash_core::providers::analyze::Marked;
use deepwash_core::scan::{Exploration, Tree, Walker};
use tempfile::TempDir;

use super::keep_unchanged;
use crate::tui::explorer::describe_mark;

fn create(folder: &Path, files: &[&str]) {
    for file in files {
        let file = folder.join(file);
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(file, vec![1; 20_000]).unwrap();
    }
}

fn walk(folder: &Path) -> Arc<Tree> {
    let exploration = Exploration::open(folder).unwrap();
    let tree = exploration.share_tree();
    let mounts = Arc::new(Mounts::load().unwrap());
    let walker = Walker::new(Some(2), mounts).unwrap();
    walker.explore(exploration, &CancelToken::new());
    tree
}

#[test]
fn reading_again_keeps_only_the_marks_of_what_did_not_change() {
    let sandbox = TempDir::new().unwrap();
    let names = [
        "same/a",
        "grown/a",
        "fewer/a",
        "fewer/b",
        "replaced/a",
        "gone/a",
        "file",
        "edited",
    ];
    create(sandbox.path(), &names);
    let tree = walk(sandbox.path());
    let root = tree.find_path(tree.root());
    let marks: Vec<Marked> = [
        "same", "grown", "fewer", "replaced", "gone", "file", "edited",
    ]
    .iter()
    .map(|name| {
        let path = root.join(name);
        describe_mark(&path, &tree.look_again(&path).unwrap()).unwrap()
    })
    .collect();
    assert_eq!(keep_unchanged(&tree, &marks), marks);

    fs::write(root.join("grown/a"), vec![1; 90_000]).unwrap();
    fs::remove_file(root.join("fewer/b")).unwrap();
    fs::rename(root.join("replaced"), root.join("elsewhere")).unwrap();
    create(&root, &["replaced/a"]);
    fs::rename(root.join("gone"), root.join("moved")).unwrap();
    fs::write(root.join("edited"), vec![2; 50_000]).unwrap();

    let kept = keep_unchanged(&walk(&root), &marks);
    let kept: Vec<PathBuf> = kept.into_iter().map(|mark| mark.path).collect();
    assert_eq!(kept, [root.join("same"), root.join("file")]);
}
