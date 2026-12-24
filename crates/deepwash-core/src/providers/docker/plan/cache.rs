use std::ops::Add;
use std::time::{Duration, SystemTime};

use super::build::DockerOpts;
use super::draft::Draft;
use super::reason::Reason;
use crate::model::{CacheLimit, DockerKind, Risk, Size};
use crate::providers::docker::CacheInfo;
use crate::providers::docker::engine::LONGEST_CACHE_REMOVAL;
use crate::units::{count_days, has_reached_age};

const SECTION: &str = "Build cache";
const OLDER: &str = "older";
const NEWER: &str = "newer";
const EVERY_RECORD: &str = "every unused record, including those made after this scan";
const NO_KNOWN_AGE: &str = "unused records, whose age cannot be told";
const EVERY_AGE: Duration = Duration::ZERO;
const FREES_NOTHING: Size = Size::Exact(0);

pub fn draft_cache(
    records: &[CacheInfo],
    engine_time: Option<SystemTime>,
    options: &DockerOpts,
) -> Vec<Draft> {
    let cache_days = options.cache_days;
    let unused = records.iter().filter(|record| !record.in_use);
    let Some(now) = engine_time else {
        let takes_every_age = options.all || count_days(cache_days) == EVERY_AGE;
        return draft_without_ages(&unused.collect::<Vec<_>>(), takes_every_age);
    };
    let (gone_with_the_older, newer): (Vec<&CacheInfo>, Vec<&CacheInfo>) =
        unused.partition(|record| goes_with_the_older(record, now, cache_days));
    let is_old = |record: &&CacheInfo| is_surely_old(record, now, cache_days);
    let ageless = gone_with_the_older.iter().filter(|record| !is_old(record));
    let ageless = ageless.count();
    if ageless == gone_with_the_older.len() {
        let every_record = [gone_with_the_older, newer].concat();
        return draft_newer(&every_record, cache_days).into_iter().collect();
    }
    let older = draft_older(&gone_with_the_older, ageless, now, cache_days);
    let newer = draft_newer(&newer, cache_days).map(|mut newer| {
        newer.blockers = vec![(DockerKind::BuildCache, OLDER.into())];
        newer
    });
    [older].into_iter().chain(newer).collect()
}

fn draft_without_ages(records: &[&CacheInfo], takes_every_age: bool) -> Vec<Draft> {
    if records.is_empty() {
        return Vec::new();
    }
    let mut draft = if takes_every_age {
        let mut draft = draft_row(OLDER, EVERY_RECORD.into(), records);
        draft.cache_limit = Some(CacheLimit::EveryUnusedRecord);
        draft.doubts.push(Reason::EngineTimeUnknown);
        draft
    } else {
        let mut draft = draft_row(OLDER, NO_KNOWN_AGE.into(), records);
        draft.protection = Some(Reason::EngineTimeUnknown);
        draft
    };
    draft.risk = Risk::Costly;
    vec![draft]
}

fn goes_with_the_older(record: &CacheInfo, now: SystemTime, days: u32) -> bool {
    let every_age_goes = count_days(days) == EVERY_AGE;
    let surely_goes = |last_used| {
        let age = now.duration_since(last_used);
        age.is_ok_and(|age| age >= count_age_that_surely_goes(days))
    };
    every_age_goes || record.last_used.is_none_or(surely_goes)
}

fn count_age_that_surely_goes(days: u32) -> Duration {
    count_days(days) + LONGEST_CACHE_REMOVAL
}

fn is_surely_old(record: &CacheInfo, now: SystemTime, days: u32) -> bool {
    find_last_use(record).is_some_and(|last_use| has_reached_age(last_use, now, days))
}

fn find_last_use(record: &CacheInfo) -> Option<SystemTime> {
    record.last_used.or(record.created)
}

fn draft_older(records: &[&CacheInfo], ageless: usize, now: SystemTime, cache_days: u32) -> Draft {
    let label = write_label_of_older(ageless, cache_days);
    let mut draft = draft_row(OLDER, label, records);
    draft.cache_limit = find_limit(now, cache_days);
    if ageless > 0 {
        draft.doubts.push(Reason::TakesAgelessRecords {
            days: cache_days,
            count: ageless,
        });
    }
    draft.risk = if draft.may_be_ticked() {
        Risk::Safe
    } else {
        Risk::Costly
    };
    draft
}

fn write_label_of_older(ageless: usize, cache_days: u32) -> String {
    if count_days(cache_days) == EVERY_AGE {
        return EVERY_RECORD.into();
    }
    let label = format!("records unused for {cache_days} days or more");
    if ageless == 0 {
        return label;
    }
    format!("{label}, and those without a date of last use")
}

fn draft_newer(records: &[&CacheInfo], cache_days: u32) -> Option<Draft> {
    if records.is_empty() {
        return None;
    }
    let mut draft = draft_row(NEWER, EVERY_RECORD.into(), records);
    draft.cache_limit = Some(CacheLimit::EveryUnusedRecord);
    draft.doubts = vec![Reason::CacheStillUseful(cache_days)];
    draft.risk = Risk::Costly;
    Some(draft)
}

fn find_limit(now: SystemTime, cache_days: u32) -> Option<CacheLimit> {
    match count_days(cache_days) {
        EVERY_AGE => Some(CacheLimit::EveryUnusedRecord),
        _ => {
            let shown_age = count_age_that_surely_goes(cache_days);
            let moment = now.checked_sub(shown_age)?;
            Some(CacheLimit::UnusedSince { moment, shown_age })
        }
    }
}

fn draft_row(row: &str, label: String, records: &[&CacheInfo]) -> Draft {
    let mut draft = Draft::new(DockerKind::BuildCache, row, SECTION, label);
    draft.size = estimate_what_is_freed(records);
    draft.last_used = find_newest_use(records);
    draft.details = vec![("Records", records.len().to_string())];
    let shared = records.iter().filter(|record| record.shared).count();
    if shared > 0 {
        let name = "Records shared with images, which free nothing";
        draft.details.push((name, shared.to_string()));
    }
    draft
}

fn estimate_what_is_freed(records: &[&CacheInfo]) -> Size {
    let sizes = records.iter().map(|record| {
        if record.shared {
            FREES_NOTHING
        } else {
            record.size
        }
    });
    match sizes.reduce(Size::add) {
        Some(Size::Exact(bytes)) => Size::Estimated(bytes),
        total => total.unwrap_or(Size::Unknown),
    }
}

fn find_newest_use(records: &[&CacheInfo]) -> Option<SystemTime> {
    let uses: Option<Vec<SystemTime>> =
        records.iter().map(|record| find_last_use(record)).collect();
    uses?.into_iter().max()
}
