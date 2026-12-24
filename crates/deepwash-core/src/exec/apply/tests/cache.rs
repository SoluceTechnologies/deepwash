use std::time::{Duration, SystemTime, UNIX_EPOCH};

use super::fake_engine::{FakeEngine, describe_cache};
use super::fixtures::Workshop;
use crate::model::{CacheLimit, Item};
use crate::providers::docker::plan::tests::fixtures::now;

const ONE_HOUR: Duration = Duration::from_secs(3_600);
const SEVEN_DAYS: Duration = Duration::from_secs(7 * 86_400);
const NINE_DAYS_AFTER_1970: Duration = Duration::from_secs(9 * 86_400);

fn limit_to(moment: SystemTime) -> Option<CacheLimit> {
    let shown_age = SEVEN_DAYS;
    Some(CacheLimit::UnusedSince { moment, shown_age })
}

fn describe_old_limit() -> Option<CacheLimit> {
    limit_to(UNIX_EPOCH + NINE_DAYS_AFTER_1970)
}

#[test]
fn each_row_of_the_cache_goes_with_its_own_age_and_the_older_one_first() {
    let mut workshop = Workshop::new();
    workshop.add_item(Item {
        blocked_by: vec!["older".into()],
        ..describe_cache("newer", Some(CacheLimit::EveryUnusedRecord))
    });
    workshop.add_item(describe_cache("older", describe_old_limit()));
    let engine = FakeEngine::default();
    let applied = workshop.apply_with_engine(&engine);
    assert_eq!(
        engine.list_every_call(),
        [
            "identity",
            "identity",
            "time",
            "cache unused since 1970-01-10 00:00 UTC",
            "identity",
            "cache every unused record"
        ]
    );
    assert_eq!(applied.report.removed, 2);
}

#[test]
fn the_newer_cache_stays_when_the_older_one_was_not_removed() {
    let mut workshop = Workshop::new();
    workshop.add_item(describe_cache("older", describe_old_limit()));
    workshop.add_item(Item {
        blocked_by: vec!["older".into()],
        ..describe_cache("newer", Some(CacheLimit::EveryUnusedRecord))
    });
    let engine = FakeEngine {
        refused: vec!["unused since 1970-01-10 00:00 UTC".into()],
        ..FakeEngine::default()
    };
    let applied = workshop.apply_with_engine(&engine);
    assert!(applied.explain_skip("newer").contains("must go first"));
    assert_eq!(
        engine.list_removals(),
        ["cache unused since 1970-01-10 00:00 UTC"]
    );
}

#[test]
fn a_cache_without_an_age_stays_whatever_the_settings_say() {
    refuse_cache_with(None, &FakeEngine::default());
}

#[test]
fn a_clock_of_the_engine_that_went_back_beyond_the_limit_keeps_the_cache() {
    let limit = limit_to(now() + ONE_HOUR);
    refuse_cache_with(limit, &FakeEngine::default());
}

#[test]
fn a_clock_of_the_engine_set_back_since_the_scan_keeps_records_that_were_shown_as_newer() {
    let limit = limit_to(now() - SEVEN_DAYS + ONE_HOUR);
    refuse_cache_with(limit, &FakeEngine::default());
}

#[test]
fn an_engine_that_hides_its_time_keeps_every_row_that_depends_on_an_age() {
    let hides_its_time = || FakeEngine {
        hides_its_time: true,
        ..FakeEngine::default()
    };
    refuse_cache_with(describe_old_limit(), &hides_its_time());
    let mut workshop = Workshop::new();
    workshop.add_item(describe_cache("newer", Some(CacheLimit::EveryUnusedRecord)));
    let applied = workshop.apply_with_engine(&hides_its_time());
    assert_eq!(applied.report.removed, 1);
}

fn refuse_cache_with(limit: Option<CacheLimit>, engine: &FakeEngine) {
    let mut workshop = Workshop::new();
    workshop.add_item(describe_cache("cache", limit));
    let applied = workshop.apply_with_engine(engine);
    assert!(applied.explain_skip("cache").contains("cannot be told"));
    assert!(engine.list_removals().is_empty());
}
