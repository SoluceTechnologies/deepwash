use std::thread;

use tempfile::TempDir;

use super::fixtures::{explore_with, read_folder};
use crate::model::{CancelToken, Size};
use crate::scan::tests::fixtures::{start_walker, start_walker_with_threads, write_file};
use crate::scan::{FolderFacts, FolderState, Tree};

fn watch_while(is_walking: impl Fn() -> bool, tree: &Tree) -> Vec<FolderFacts> {
    let mut seen = Vec::new();
    loop {
        let may_still_change = is_walking();
        let facts = tree.read(tree.root());
        if seen.last() != Some(&facts) {
            seen.push(facts);
        }
        if !may_still_change {
            return seen;
        }
    }
}

#[test]
fn a_reader_during_the_walk_sees_sizes_that_only_grow() {
    let sandbox = TempDir::new().unwrap();
    for index in 0..2_000 {
        write_file(&sandbox.path().join(format!("{}/{index}", index % 200)), 10);
    }
    let tree = Tree::new(sandbox.path().to_path_buf());

    let walker = start_walker();
    let cancel = CancelToken::new();
    let seen = thread::scope(|scope| {
        let walk = scope.spawn(|| walker.explore(&tree, &cancel));
        watch_while(|| !walk.is_finished(), &tree)
    });

    for pair in seen.windows(2) {
        assert!(pair[0].size.known_bytes() <= pair[1].size.known_bytes());
        assert!(pair[0].files <= pair[1].files);
        assert!(pair[0].newest <= pair[1].newest);
    }
    let (last, earlier) = seen.split_last().unwrap();
    for facts in earlier {
        assert!(matches!(facts.size, Size::AtLeast(_)), "{facts:?}");
    }
    assert!(matches!(last.size, Size::Exact(_)), "{last:?}");
    assert_eq!(last.files, 2_000);
}

#[test]
fn a_walk_cancelled_before_it_starts_enters_nothing_and_says_so() {
    let sandbox = TempDir::new().unwrap();
    write_file(&sandbox.path().join("nested/file"), 10_000);
    let tree = Tree::new(sandbox.path().to_path_buf());
    let cancel = CancelToken::new();
    cancel.cancel();

    let explored = start_walker().explore(&tree, &cancel);

    assert!(!explored.is_complete);
    assert_eq!(explored.entries, 0);
    let root = tree.read(tree.root());
    assert_eq!(root.state, FolderState::PartlyRead);
    assert!(matches!(root.size, Size::AtLeast(_)), "{root:?}");
}

#[test]
fn every_folder_is_read_when_the_walk_has_ended() {
    let sandbox = TempDir::new().unwrap();
    for name in ["a/b/c/file", "a/b/file", "d/file"] {
        write_file(&sandbox.path().join(name), 10);
    }
    for threads in [1, 16] {
        let walker = start_walker_with_threads(threads);
        let (tree, _) = explore_with(&walker, sandbox.path());
        for folder in ["a", "a/b", "a/b/c", "d"] {
            assert_eq!(read_folder(&tree, folder).state, FolderState::Read);
        }
    }
}
