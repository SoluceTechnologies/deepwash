use std::path::Path;
use std::time::{Duration, SystemTime};

use crate::dates::pick_modification_time;
use crate::layout::HARD_LINKED_NAME;
use crate::{MIN_FILES, TemporaryTree};

#[test]
fn same_seed_gives_same_tree() {
    let (first, second) = (
        TemporaryTree::generate(2000, 7).unwrap(),
        TemporaryTree::generate(2000, 7).unwrap(),
    );
    assert_eq!(first.truth, second.truth);
    assert_eq!(first.list_entries(), second.list_entries());
    assert_ne!(
        first.list_entries(),
        TemporaryTree::generate(2000, 8).unwrap().list_entries()
    );
}

#[test]
fn modification_times_are_past_dates() {
    let limit = SystemTime::now() - Duration::from_secs(30 * 86_400);
    for (path, (_, modified)) in TemporaryTree::generate(MIN_FILES, 1)
        .unwrap()
        .list_entries()
    {
        assert!(modified < limit, "{path:?} is recent");
    }
}

#[test]
fn hard_linked_names_get_the_same_date_whatever_the_walk_order() {
    let cache_name = Path::new(".npm/_cacache/content-v2").join(HARD_LINKED_NAME);
    let installed_name = Path::new("Projects/web-app/node_modules/left").join(HARD_LINKED_NAME);
    assert_eq!(
        pick_modification_time(7, &cache_name),
        pick_modification_time(7, &installed_name)
    );
}
