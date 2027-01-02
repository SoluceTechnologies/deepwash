use std::time::{Duration, Instant};

use super::DebugLog;

#[test]
fn times_count_from_the_start_of_the_program() {
    let long_ago = Instant::now().checked_sub(Duration::from_secs(5)).unwrap();
    let mut log = DebugLog::open(true, long_ago);
    log.note_frame(true);
    let first = log.lines.first().unwrap();
    let time = first.strip_prefix("first frame drawn after ").unwrap();
    let time: f64 = time.trim_end_matches(" ms").parse().unwrap();
    assert!((5_000.0..60_000.0).contains(&time), "{first}");
}
