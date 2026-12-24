use super::cache::{EVERY_RECORD, OLDER, describe_cache, list_ids, read_limit};
use super::fixtures::*;
use crate::model::{CacheLimit, Plan, Risk, Size};
use crate::providers::docker::plan::{DockerOpts, build};
use crate::providers::docker::{CacheInfo, Snapshot};

fn plan_without_time(records: Vec<CacheInfo>, options: &DockerOpts) -> Plan {
    let snapshot = Snapshot {
        engine_time: None,
        ..describe_cache(records)
    };
    build(&snapshot, options)
}

fn describe_two_records() -> Vec<CacheInfo> {
    vec![describe_record("a", 30), describe_record("b", 1)]
}

#[test]
fn records_that_an_age_would_choose_cannot_go() {
    let plan = plan_without_time(describe_two_records(), &DEFAULTS);
    assert_eq!(list_ids(&plan), [OLDER]);
    let item = find(&plan, OLDER);
    assert!(read_protection(item).contains("does not say its time"));
    assert_eq!((read_limit(item), item.preselected), (None, false));
    assert_eq!(item.label, "unused records, whose age cannot be told");
    assert_eq!(item.size, Size::Estimated(20));
}

#[test]
fn every_unused_record_can_go_but_only_all_ticks_it() {
    let every_age = DockerOpts {
        cache_days: 0,
        ..DEFAULTS
    };
    for (options, is_ticked) in [(every_age, false), (EVERYTHING, true)] {
        let plan = plan_without_time(describe_two_records(), &options);
        assert_eq!(list_ids(&plan), [OLDER]);
        let item = find(&plan, OLDER);
        assert_eq!(read_limit(item), Some(CacheLimit::EveryUnusedRecord));
        assert_eq!(
            (item.label.as_str(), item.risk),
            (EVERY_RECORD, Risk::Costly)
        );
        assert_eq!(list_ticked(&plan).len(), usize::from(is_ticked));
        let details = &item.details;
        let is_said = |(_, reason): &(String, String)| reason.contains("does not say its time");
        assert!(details.iter().any(is_said), "{details:?}");
    }
}

#[test]
fn no_record_is_no_row() {
    assert!(plan_without_time(Vec::new(), &DEFAULTS).items.is_empty());
}
