use std::path::Path;
use std::thread;

use tempfile::TempDir;

use super::fixtures::{explore_with, read_folder};
use crate::model::{CancelToken, Size};
use crate::scan::tests::fixtures::{start_walker, start_walker_with_threads, write_file};
use crate::scan::{Exploration, FolderFacts, FolderState, Walker};

const MOST_ATTEMPTS: usize = 100;

fn watch_a_walk(walker: &Walker, root: &Path) -> Vec<FolderFacts> {
    let exploration = Exploration::new(root.to_path_buf());
    let tree = exploration.share_tree();
    let cancel = CancelToken::new();
    thread::scope(|scope| {
        let walk = scope.spawn(|| walker.explore(exploration, &cancel));
        let mut seen = Vec::new();
        loop {
            let may_still_change = !walk.is_finished();
            let facts = tree.read(tree.root());
            if seen.last() != Some(&facts) {
                seen.push(facts);
            }
            if !may_still_change {
                return seen;
            }
        }
    })
}

fn is_half_way(root: &FolderFacts) -> bool {
    root.state == FolderState::Walking && root.files > 0
}

#[test]
fn a_reader_during_the_walk_sees_sizes_that_only_grow() {
    let sandbox = TempDir::new().unwrap();
    for index in 0..2_000 {
        write_file(&sandbox.path().join(format!("{}/{index}", index % 200)), 10);
    }
    let walker = start_walker();
    let seen = (0..MOST_ATTEMPTS)
        .map(|_| watch_a_walk(&walker, sandbox.path()))
        .find(|seen| seen.iter().any(is_half_way))
        .expect("the reader never saw a walk half way");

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
    let exploration = Exploration::new(sandbox.path().to_path_buf());
    let tree = exploration.share_tree();
    let cancel = CancelToken::new();
    cancel.cancel();

    let explored = start_walker().explore(exploration, &cancel);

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
