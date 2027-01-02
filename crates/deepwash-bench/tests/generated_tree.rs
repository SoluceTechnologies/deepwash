use std::sync::Arc;

use deepwash_bench::TemporaryTree;
use deepwash_core::model::{CancelToken, Size};
use deepwash_core::platform::{Mounts, metadata};
use deepwash_core::scan::Walker;

#[test]
fn generated_tree_total_matches_truth() {
    let tree = TemporaryTree::generate(3000, 11).unwrap();
    let mounts = Arc::new(Mounts::load().unwrap());
    let walker = Walker::new(None, mounts).unwrap();

    let measured = walker.measure(tree.root(), &CancelToken::new());

    assert_eq!(measured.entries, tree.truth.entries);
    if cfg!(unix) {
        let root_itself = metadata(tree.root()).unwrap().allocated.unwrap();
        let expected_bytes = tree.truth.allocated_bytes + root_itself;
        let expected_size = match measured.unreadable_folders {
            0 => Size::Exact(expected_bytes),
            _ => Size::AtLeast(expected_bytes),
        };
        assert_eq!(measured.size, expected_size);
        assert_eq!(measured.shared_bytes, 0);
    }
}
