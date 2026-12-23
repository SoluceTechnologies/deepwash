use std::time::{Duration, SystemTime};

use super::sample_tree::SampleTree;
use crate::MIN_FILES;

#[test]
fn same_seed_gives_same_tree() {
    let (first, second) = (SampleTree::generate(2000, 7), SampleTree::generate(2000, 7));
    assert_eq!(first.truth, second.truth);
    assert_eq!(first.list_entries(), second.list_entries());
    assert_ne!(
        first.list_entries(),
        SampleTree::generate(2000, 8).list_entries()
    );
}

#[test]
fn modification_times_are_past_dates() {
    let limit = SystemTime::now() - Duration::from_secs(30 * 86_400);
    for (path, (_, modified)) in SampleTree::generate(MIN_FILES, 1).list_entries() {
        assert!(modified < limit, "{path:?} is recent");
    }
}
