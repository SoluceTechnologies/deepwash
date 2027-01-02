use std::time::{Duration, Instant};

use deepwash_core::model::CancelToken;

use crate::commands::Watcher;

const ONE_HOUR: Duration = Duration::from_secs(3_600);

#[test]
fn a_cancelled_look_gives_no_sample() {
    let cancel = CancelToken::new();
    cancel.cancel();
    assert!(Watcher::with_early_rates(ONE_HOUR).look(&cancel).is_none());
}

#[test]
fn the_next_look_is_counted_from_the_start_of_the_one_before() {
    let cancel = CancelToken::new();
    cancel.cancel();
    let mut watcher = Watcher::with_early_rates(ONE_HOUR);
    for gap in [Duration::from_secs(1), ONE_HOUR, ONE_HOUR] {
        let before = Instant::now();
        watcher.look(&cancel);
        let after = Instant::now();
        let next = watcher.find_next_moment();
        assert!((before + gap..=after + gap).contains(&next));
    }
    let mut single = Watcher::new(ONE_HOUR, ONE_HOUR);
    let before = Instant::now();
    single.look(&cancel);
    assert!(single.find_next_moment() >= before + ONE_HOUR);
}
