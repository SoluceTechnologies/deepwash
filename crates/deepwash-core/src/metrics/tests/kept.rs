use std::time::{Duration, Instant};

use crate::metrics::kept::Kept;
use crate::metrics::{Missing, Part};

#[test]
fn a_slow_reading_is_kept_for_its_time_with_its_reasons() {
    let mut kept = Kept::new(Duration::from_secs(5));
    let start = Instant::now();
    let mut count = 0;
    let mut read_after = |seconds: u64| {
        let mut missing = Vec::new();
        let now = start + Duration::from_secs(seconds);
        let value = kept.read(now, &mut missing, |missing| {
            count += 1;
            missing.push(Missing::new(Part::Fans, format!("reading {count}")));
            count
        });
        (value, missing.pop().unwrap().why)
    };
    assert_eq!(read_after(0), (1, "reading 1".into()));
    assert_eq!(read_after(4), (1, "reading 1".into()));
    assert_eq!(read_after(5), (2, "reading 2".into()));
    assert_eq!(read_after(9), (2, "reading 2".into()));
    assert_eq!(read_after(60), (3, "reading 3".into()));
}
