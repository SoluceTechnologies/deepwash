use std::hint::spin_loop;
use std::path::Path;
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

use deepwash_core::model::{CancelToken, Size};
use deepwash_core::platform::Mounts;
use deepwash_core::scan::{Exploration, FolderFacts, FolderState, Walker};

use crate::TemporaryTree;

const FILES: u64 = 50_000;
const MOST_ATTEMPTS: usize = 20;
const LONGEST_END: Duration = Duration::from_millis(200);

fn start_walker(threads: usize) -> Walker {
    Walker::new(Some(threads), Arc::new(Mounts::load().unwrap())).unwrap()
}

#[test]
fn the_total_is_the_one_of_measure() {
    let files = TemporaryTree::generate(FILES, 3).unwrap();
    let root = files.root().canonicalize().unwrap();
    for threads in [1, 16] {
        let walker = start_walker(threads);
        let exploration = Exploration::new(root.clone());
        let tree = exploration.share_tree();

        let explored = walker.explore(exploration, &CancelToken::new());

        let whole = tree.read(tree.root());
        let measured = walker.measure(&root, &CancelToken::new());
        assert_eq!(whole.size.known_bytes(), measured.size.known_bytes());
        assert_eq!(
            matches!(whole.size, Size::AtLeast(_)),
            matches!(measured.size, Size::AtLeast(_))
        );
        assert_eq!(explored.entries, measured.entries);
        assert_eq!(whole.newest, measured.newest);
        assert_eq!(explored.is_complete, measured.unreadable_folders == 0);
    }
    files.remove().unwrap();
}

#[test]
fn a_cancelled_walk_ends_within_200_ms() {
    let files = TemporaryTree::generate(FILES, 4).unwrap();
    let root = files.root().canonicalize().unwrap();
    let whole = start_walker(1).measure(&root, &CancelToken::new()).entries;

    let was_cut_in_time = (0..MOST_ATTEMPTS).any(|_| cancel_after_the_first_files(&root, whole));

    assert!(was_cut_in_time);
    files.remove().unwrap();
}

fn cancel_after_the_first_files(root: &Path, whole: u64) -> bool {
    let walker = start_walker(1);
    let exploration = Exploration::new(root.to_path_buf());
    let tree = exploration.share_tree();
    let cancel = CancelToken::new();
    let (explored, time_to_end) = thread::scope(|scope| {
        let walk = scope.spawn(|| walker.explore(exploration, &cancel));
        let is_still_empty =
            |root: FolderFacts| root.files == 0 && root.state == FolderState::Walking;
        while is_still_empty(tree.read(tree.root())) {
            spin_loop();
        }
        cancel.cancel();
        let cancelled_at = Instant::now();
        (walk.join().unwrap(), cancelled_at.elapsed())
    });
    let was_cut = explored.entries < whole;
    if was_cut {
        assert!(!explored.is_complete);
        let state = tree.read(tree.root()).state;
        assert_eq!(state, FolderState::PartlyRead);
    }
    was_cut && time_to_end < LONGEST_END
}
