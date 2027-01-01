use std::path::Path;
use std::time::{Duration, Instant};

use super::Keeper;

#[test]
fn a_reading_is_kept_for_its_own_time() {
    let mut keeper = Keeper::default();
    let start = Instant::now();
    let mut count = 0;
    let mut read_after = |name: &str, seconds: u64, lifetime: u64| {
        let now = start + Duration::from_secs(seconds);
        keeper.read(Path::new(name), now, || {
            count += 1;
            (count, Duration::from_secs(lifetime))
        })
    };
    assert_eq!(read_after("chip", 0, 5), 1);
    assert_eq!(read_after("card", 0, 15), 2);
    assert_eq!(read_after("chip", 4, 5), 1);
    assert_eq!(read_after("chip", 5, 5), 3);
    assert_eq!(read_after("card", 14, 15), 2);
    assert_eq!(read_after("card", 15, 0), 4);
    assert_eq!(read_after("card", 15, 0), 5);
}
