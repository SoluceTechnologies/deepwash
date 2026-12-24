use std::time::Duration;

use super::fixtures::*;
use crate::model::{CacheLimit, Item, Plan, Risk, Selection, Size, Target};
use crate::providers::docker::plan::{DockerOpts, build};
use crate::providers::docker::{CacheInfo, EngineKind, Snapshot};

const OLDER: &str = "build_cache:older@default";
const NEWER: &str = "build_cache:newer@default";
const EVERY_RECORD: &str = "every unused record, including those made after this scan";
const ONE_DAY: Duration = Duration::from_secs(86_400);

fn describe_cache(records: Vec<CacheInfo>) -> Snapshot {
    Snapshot {
        cache: Some(records),
        ..describe_engine()
    }
}

fn plan_cache(records: Vec<CacheInfo>) -> Plan {
    plan(&describe_cache(records))
}

fn list_ids(plan: &Plan) -> Vec<&str> {
    plan.items.iter().map(|item| item.id.as_str()).collect()
}

fn describe_limit(days: u64) -> Option<CacheLimit> {
    Some(CacheLimit::UnusedSince {
        moment: days_ago(days)?,
        shown_age: Duration::from_secs(days * 86_400),
    })
}

fn read_limit(item: &Item) -> Option<CacheLimit> {
    match &item.target {
        Target::Docker { cache_limit, .. } => *cache_limit,
        Target::Path { .. } => None,
    }
}

#[test]
fn cache_8_days_ticked_6_days_not() {
    let in_use = CacheInfo {
        in_use: true,
        ..describe_record("used", 30)
    };
    let records = vec![describe_record("a", 8), describe_record("b", 6), in_use];
    let plan = plan_cache(records);
    assert_eq!(list_ids(&plan), [OLDER, NEWER]);
    assert_eq!(list_ticked(&plan), [OLDER]);
    assert_not_ticked(&plan, NEWER, "used or made in the last 7 days");
    let (older, newer) = (find(&plan, OLDER), find(&plan, NEWER));
    assert_eq!(older.label, "records unused for 7 days or more");
    assert_eq!(newer.label, EVERY_RECORD);
    assert_eq!((older.risk, newer.risk), (Risk::Safe, Risk::Costly));
    assert_eq!(
        (older.size, newer.size),
        (Size::Estimated(10), Size::Estimated(10))
    );
    assert_eq!(newer.blocked_by, [OLDER]);
    assert_eq!(read_limit(older), describe_limit(7));
    assert_eq!(read_limit(newer), Some(CacheLimit::EveryUnusedRecord));
    assert_eq!(
        (older.last_used, newer.last_used),
        (days_ago(8), days_ago(6))
    );
}

#[test]
fn a_record_changes_row_at_exactly_7_days() {
    let mut record = describe_record("a", 7);
    assert_eq!(list_ids(&plan_cache(vec![record.clone()])), [OLDER]);
    record.last_used = record.last_used.map(|date| date + Duration::from_secs(1));
    assert_eq!(list_ids(&plan_cache(vec![record])), [NEWER]);
}

#[test]
fn newer_records_alone_wait_for_nothing() {
    let plan = plan_cache(vec![describe_record("a", 1)]);
    assert!(find(&plan, NEWER).blocked_by.is_empty());
    assert_eq!(find(&plan, NEWER).label, EVERY_RECORD);
    assert!(list_ticked(&plan).is_empty());
}

#[test]
fn records_in_use_are_no_row() {
    let in_use = CacheInfo {
        in_use: true,
        ..describe_record("a", 30)
    };
    assert_eq!(plan_cache(vec![in_use]), Plan::default());
    assert_eq!(plan_cache(Vec::new()), Plan::default());
}

#[test]
fn a_record_that_was_never_used_counts_from_its_creation() {
    let never_used = |days: u64| CacheInfo {
        last_used: None,
        ..describe_record("never", days)
    };
    let plan = plan_cache(vec![never_used(8)]);
    assert_eq!(list_ticked(&plan), [OLDER]);
    assert_eq!(find(&plan, OLDER).last_used, days_ago(8));
    assert_eq!(list_ids(&plan_cache(vec![never_used(2)])), [NEWER]);
}

#[test]
fn a_recent_record_that_the_engine_would_take_with_the_older_ones_unticks_them() {
    for created in [days_ago(2), None, Some(now() + ONE_DAY)] {
        let doubtful = CacheInfo {
            last_used: None,
            created,
            ..describe_record("never", 0)
        };
        let plan = plan_cache(vec![describe_record("old", 30), doubtful]);
        assert_eq!(list_ids(&plan), [OLDER]);
        let expected = "also takes records without a date of last use that were made in the last 7 days, or whose age is not known: 1";
        assert_not_ticked(&plan, OLDER, expected);
        let older = find(&plan, OLDER);
        assert_eq!(
            older.label,
            "records unused for 7 days or more, and those without a date of last use"
        );
        assert_eq!(
            (older.size, older.risk),
            (Size::Estimated(20), Risk::Costly)
        );
        assert_eq!(older.last_used, created);
    }
}

#[test]
fn a_last_use_in_the_future_is_newer() {
    let future = CacheInfo {
        last_used: Some(now() + ONE_DAY),
        ..describe_record("future", 0)
    };
    let plan = plan_cache(vec![describe_record("old", 30), future.clone()]);
    assert_eq!(list_ids(&plan), [OLDER, NEWER]);
    let options = DockerOpts {
        cache_days: 0,
        ..DEFAULTS
    };
    let snapshot = describe_cache(vec![describe_record("old", 30), future]);
    let plan = build(&snapshot, &options);
    assert_eq!(list_ids(&plan), [OLDER]);
    assert!(list_ticked(&plan).is_empty());
    let limit = read_limit(find(&plan, OLDER));
    assert_eq!(limit, Some(CacheLimit::EveryUnusedRecord));
    assert_eq!(find(&plan, OLDER).label, EVERY_RECORD);
}

#[test]
fn the_age_comes_from_the_options() {
    let options = DockerOpts {
        cache_days: 30,
        ..DEFAULTS
    };
    let records = vec![describe_record("a", 30), describe_record("b", 29)];
    let plan = build(&describe_cache(records), &options);
    assert_eq!(list_ids(&plan), [OLDER, NEWER]);
    assert_eq!(read_limit(find(&plan, OLDER)), describe_limit(30));
}

#[test]
fn a_new_scan_moves_the_limit_and_drops_the_tick() {
    let snapshot = describe_cache(vec![describe_record("a", 30)]);
    let selection = Selection::preselected(&plan(&snapshot));
    assert!(selection.holds(find(&plan(&snapshot), OLDER)));
    let later = Snapshot {
        engine_time: Some(now() + ONE_DAY),
        ..snapshot
    };
    let later = plan(&later);
    assert!(!selection.holds(find(&later, OLDER)));
}

#[test]
fn without_the_time_of_the_engine_no_record_can_go() {
    let snapshot = Snapshot {
        engine_time: None,
        ..describe_cache(vec![describe_record("a", 30), describe_record("b", 1)])
    };
    for cache_days in [0, 7] {
        let options = DockerOpts {
            cache_days,
            ..DEFAULTS
        };
        let plan = build(&snapshot, &options);
        assert_eq!(list_ids(&plan), [OLDER]);
        let item = find(&plan, OLDER);
        assert!(read_protection(item).contains("does not say its time"));
        assert_eq!((read_limit(item), item.preselected), (None, false));
        assert_eq!(item.label, "unused records, whose age cannot be told");
        assert_eq!(item.size, Size::Estimated(20));
    }
    let empty = Snapshot {
        engine_time: None,
        ..describe_cache(Vec::new())
    };
    assert!(plan(&empty).items.is_empty());
}

#[test]
fn a_shared_record_frees_nothing() {
    let shared = CacheInfo {
        shared: true,
        size: Size::Exact(1_000),
        ..describe_record("a", 30)
    };
    let plan = plan_cache(vec![shared, describe_record("b", 30)]);
    let item = find(&plan, OLDER);
    assert_eq!(item.size, Size::Estimated(10));
    assert_eq!(read_detail(item, "Records"), Some("2"));
    let shared = read_detail(item, "Records shared with images, which free nothing");
    assert_eq!(shared, Some("1"));
}

#[test]
fn a_total_with_an_unknown_part_does_not_look_whole() {
    let unknown = CacheInfo {
        size: Size::Unknown,
        ..describe_record("a", 30)
    };
    let plan = plan_cache(vec![unknown.clone(), describe_record("b", 30)]);
    assert_eq!(find(&plan, OLDER).size, Size::AtLeast(10));
    assert_eq!(find(&plan_cache(vec![unknown]), OLDER).size, Size::Unknown);
}

#[test]
fn podman_has_no_build_cache_row() {
    let mut snapshot = describe_cache(vec![describe_record("a", 30)]);
    snapshot.endpoint.kind = EngineKind::Podman;
    assert!(plan(&snapshot).items.is_empty());
}

#[test]
fn only_an_engine_that_has_no_build_cache_is_said_to_have_none() {
    let mut snapshot = Snapshot {
        cache: None,
        notes: vec!["from the scan".into()],
        ..describe_engine()
    };
    assert_eq!(plan(&snapshot).notes, ["from the scan"]);
    snapshot.endpoint.kind = EngineKind::Podman;
    let expected = ["from the scan", "Build cache: not available on this engine"];
    assert_eq!(plan(&snapshot).notes, expected);
}
