use std::time::Duration;

use super::Timings;

#[test]
fn median_ignores_the_order_and_the_extremes() {
    let runs = [9, 1, 3, 2, 100].map(Duration::from_secs).to_vec();
    let timings = Timings::from_runs(runs).unwrap();
    assert_eq!(timings.median, Duration::from_secs(3));
    assert_eq!(timings.slowest, Duration::from_secs(100));
}

#[test]
fn no_run_has_no_timings() {
    assert!(Timings::from_runs(Vec::new()).is_none());
}
