use serde_json::{Value, json};

use super::connected_fixtures::Connected;
use crate::providers::docker::tests::fake_engine::Reply;

const OLDER: &str = "build_cache:older";
const PRUNE: &str = "POST /build/prune";
const SCANNED_AT: &str = "2030-01-08T00:00:00Z";
const LONGEST_REMOVAL: u64 = 60 + 1_800;
const SEVEN_DAYS: u64 = 7 * 86_400;

fn describe_record(id: &str, last_used: &str) -> Value {
    json!({
        "ID": id, "InUse": false, "Shared": false, "Size": 10,
        "CreatedAt": "2029-01-01T00:00:00Z", "LastUsedAt": last_used
    })
}

fn scan_cache(last_uses: &[&str]) -> Connected {
    let mut connected = Connected::new();
    let records = last_uses.iter().map(|date| describe_record(date, date));
    let records: Vec<Value> = records.collect();
    let cache = json!({ "TotalCount": records.len(), "Items": records });
    let usage = json!({ "VolumeUsage": {}, "BuildCacheUsage": cache });
    connected.server.answer("/system/df", usage);
    connected.server.tell_time(SCANNED_AT);
    let freed = json!({ "SpaceReclaimed": 10 });
    connected.server.answer(PRUNE, freed);
    connected.scan(false);
    connected
}

fn list_rows(connected: &Connected) -> Vec<(String, u64)> {
    let items = connected.plan().items.iter();
    let rows = items.filter(|item| item.id.starts_with("build_cache:"));
    rows.map(|item| (item.id.clone(), item.size.known_bytes()))
        .collect()
}

#[test]
fn records_are_split_with_the_clock_of_the_engine() {
    let connected = scan_cache(&["2029-12-31T23:29:00Z", "2029-12-31T23:29:01Z"]);
    let expected = [
        (connected.identify(OLDER), 10),
        (connected.identify("build_cache:newer"), 10),
    ];
    assert_eq!(list_rows(&connected), expected);
}

#[test]
fn a_record_that_the_margin_would_leave_is_not_promised() {
    let connected = scan_cache(&["2029-12-31T23:50:00Z"]);
    let expected = [(connected.identify("build_cache:newer"), 10)];
    assert_eq!(list_rows(&connected), expected);
}

#[test]
fn the_age_is_counted_until_the_time_of_the_engine_and_leaves_a_margin() {
    for (time, passed) in [
        (SCANNED_AT, 0),
        ("2030-01-08T02:00:00Z", 7_200),
        ("2030-01-08T00:00:00.001Z", 1),
    ] {
        let connected = scan_cache(&["2029-12-01T00:00:00Z"]);
        connected.server.tell_time(time);
        let applied = connected.remove(&[OLDER]);
        assert_eq!(applied.report.removed, 1);
        let seconds = SEVEN_DAYS + passed + LONGEST_REMOVAL;
        let changes = connected.server.list_changes();
        assert_eq!(changes.len(), 1);
        assert!(
            changes[0].contains(&format!("%22{seconds}s%22")),
            "{changes:?}"
        );
    }
}

#[test]
fn a_time_that_went_back_or_is_not_said_any_more_keeps_the_cache() {
    for time in ["2030-01-07T23:59:59Z", ""] {
        let connected = scan_cache(&["2029-12-01T00:00:00Z"]);
        connected.server.tell_time(time);
        let applied = connected.remove(&[OLDER]);
        let reason = applied.explain_skip(&connected.identify(OLDER));
        assert!(reason.contains("cannot be told"), "{reason}");
        assert!(connected.list_changes().is_empty());
    }
}

#[test]
fn a_failed_question_about_the_time_keeps_the_cache() {
    let connected = scan_cache(&["2029-12-01T00:00:00Z"]);
    connected.server.reply("/info", Reply::HangsUp);
    let applied = connected.remove(&[OLDER]);
    applied.explain_failure(&connected.identify(OLDER));
    assert!(connected.list_changes().is_empty());
}
