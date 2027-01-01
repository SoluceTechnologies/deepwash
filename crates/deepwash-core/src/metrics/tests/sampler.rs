use std::time::Duration;

use crate::metrics::{Part, Percent, Sampler};
use crate::model::CancelToken;

const SECOND: Duration = Duration::from_secs(1);

#[test]
fn a_cancelled_sample_reads_nothing() {
    let cancel = CancelToken::new();
    cancel.cancel();
    let snapshot = Sampler::new(SECOND).sample(&cancel);
    assert!(!snapshot.is_complete);
    assert!(snapshot.disks.is_empty());
    assert_eq!(snapshot.programs, None);
    assert_eq!(snapshot.memory.total, None);
}

#[test]
fn the_first_sample_has_no_rate_and_says_why() {
    let snapshot = Sampler::new(SECOND).sample(&CancelToken::new());
    assert!(snapshot.is_complete);
    assert_eq!(snapshot.processor.total, None);
    assert!(snapshot.processor.cores.is_empty());
    assert_eq!(snapshot.network, None);
    assert!(snapshot.disks.iter().all(|disk| disk.read.is_none()));
    let programs = snapshot.programs.unwrap();
    assert!(programs.iter().all(|program| program.processor.is_none()));
    let rates: Vec<_> = snapshot
        .missing
        .iter()
        .filter(|missing| missing.what == Part::Rates)
        .collect();
    assert_eq!(rates.len(), 1);
}

#[test]
fn a_cancelled_sample_gives_no_rate_to_the_next_one() {
    let mut sampler = Sampler::new(SECOND);
    sampler.sample(&CancelToken::new());
    let cancel = CancelToken::new();
    cancel.cancel();
    sampler.sample(&cancel);
    let snapshot = sampler.sample(&CancelToken::new());
    assert!(
        snapshot
            .missing
            .iter()
            .any(|missing| { missing.what == Part::Rates && missing.why.contains("first") })
    );
}

#[test]
fn a_percentage_stays_between_0_and_100() {
    assert_eq!(Percent::new(130.0).map(Percent::value), Some(100.0));
    assert_eq!(Percent::new(-1.0).map(Percent::value), Some(0.0));
    assert_eq!(Percent::new(f64::NAN), None);
    assert_eq!(Percent::of(1, 0), None);
    assert_eq!(Percent::of(57, 100).map(Percent::value), Some(57.0));
    assert_eq!(Percent::of(1, 4).map(Percent::value), Some(25.0));
}
