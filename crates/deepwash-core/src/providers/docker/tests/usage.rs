use serde_json::{Value, json};

use super::fake_engine::{FakeEngine, Reply};
use super::fixtures::{at_second, read_snapshot};
use crate::model::Size;
use crate::providers::docker::{CacheInfo, Snapshot};

const ANSWER_OF_1_52: &str = include_str!("../../../../tests/fixtures/docker/disk_usage_1_52.json");
const ANSWER_OF_1_43: &str = include_str!("../../../../tests/fixtures/docker/disk_usage_1_43.json");
const ANONYMOUS: &str = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";

fn describe_volume(name: &str, labels: &Value) -> Value {
    json!({
        "Name": name,
        "Driver": "local",
        "Mountpoint": "/made/up",
        "CreatedAt": "2024-03-01T11:20:30+01:00",
        "Labels": labels,
        "Scope": "local",
        "Options": null
    })
}

fn read_with_usage(usage: Reply) -> Snapshot {
    let server = FakeEngine::start("1.57");
    let volumes = ["data", "logs", "remote"].map(|name| describe_volume(name, &Value::Null));
    server.answer("/volumes", json!({ "Volumes": volumes }));
    server.reply("/system/df", usage);
    read_snapshot(&server).unwrap()
}

fn list_volume_sizes(snapshot: &Snapshot) -> Vec<Size> {
    snapshot.volumes.iter().map(|volume| volume.size).collect()
}

#[test]
fn new_disk_usage_shape_is_read() {
    let snapshot = read_with_usage(Reply::Text(ANSWER_OF_1_52.into()));
    assert_eq!(
        list_volume_sizes(&snapshot),
        [Size::Exact(1_500_000), Size::Exact(0), Size::Unknown]
    );
    assert_eq!(
        snapshot.cache.unwrap(),
        [
            CacheInfo {
                id: "cache1".into(),
                size: Size::Exact(2_000_000),
                in_use: false,
                shared: true,
                last_used: Some(at_second(1_709_288_430)),
                created: Some(at_second(1_704_067_200)),
            },
            CacheInfo {
                id: "cache2".into(),
                size: Size::Unknown,
                in_use: true,
                shared: false,
                last_used: None,
                created: Some(at_second(1_704_067_200)),
            }
        ]
    );
    assert!(snapshot.notes.is_empty(), "{:?}", snapshot.notes);
}

#[test]
fn missing_cache_data_gives_none() {
    let snapshot = read_with_usage(Reply::Json(200, json!({ "VolumeUsage": {} })));
    assert_eq!(snapshot.cache, None);
    assert!(
        snapshot.notes[0].contains("Build cache"),
        "{:?}",
        snapshot.notes
    );
}

#[test]
fn the_old_shape_given_by_a_new_engine_is_not_an_empty_cache() {
    let snapshot = read_with_usage(Reply::Text(ANSWER_OF_1_43.into()));
    assert_eq!(snapshot.cache, None);
    assert_eq!(list_volume_sizes(&snapshot), [Size::Unknown; 3]);
    assert_eq!(snapshot.notes.len(), 2);
}

#[test]
fn an_empty_cache_is_known_to_be_empty() {
    let usage = json!({ "VolumeUsage": {}, "BuildCacheUsage": {} });
    let snapshot = read_with_usage(Reply::Json(200, usage));
    assert_eq!(snapshot.cache, Some(Vec::new()));
    assert_eq!(list_volume_sizes(&snapshot), [Size::Unknown; 3]);
}

#[test]
fn a_cache_that_is_shown_in_part_is_not_available() {
    let record = json!({ "ID": "a", "InUse": false, "Shared": false, "Size": 1 });
    for cache in [
        json!({ "TotalCount": 2 }),
        json!({ "TotalCount": 2, "Items": [record] }),
        json!({ "TotalCount": 1, "Items": [{ "ID": "a", "Shared": false, "Size": 1 }] }),
        json!({ "TotalCount": 1, "Items": [{ "InUse": false, "Shared": false, "Size": 1 }] }),
    ] {
        let usage = json!({ "VolumeUsage": {}, "BuildCacheUsage": cache });
        let snapshot = read_with_usage(Reply::Json(200, usage));
        assert_eq!(snapshot.cache, None, "{cache}");
        assert_eq!(snapshot.notes.len(), 1, "{cache}");
    }
}

#[test]
fn a_failed_question_about_disk_usage_keeps_the_rest() {
    for reply in [
        Reply::CutInTheMiddle,
        Reply::Text("{".into()),
        Reply::Json(500, json!({ "message": "disk usage\u{1b} is running" })),
    ] {
        let snapshot = read_with_usage(reply.clone());
        assert_eq!(snapshot.volumes.len(), 3);
        assert_eq!(list_volume_sizes(&snapshot), [Size::Unknown; 3]);
        assert_eq!(snapshot.cache, None);
        assert_eq!(snapshot.notes.len(), 1, "{reply:?}");
        assert!(!snapshot.notes[0].contains('\u{1b}'));
    }
}

#[test]
fn only_volumes_and_build_cache_are_computed() {
    let server = FakeEngine::start("1.57");
    read_snapshot(&server).unwrap();
    let requests = server.list_requests();
    let question = requests.iter().find(|path| path.contains("/system/df"));
    let question = question.unwrap();
    for part in ["verbose=true", "type=volume", "type=build-cache"] {
        assert!(question.contains(part), "{question}");
    }
}

#[test]
fn an_anonymous_volume_is_recognised_by_its_label_or_its_name() {
    let server = FakeEngine::start("1.57");
    let labelled = json!({ "com.docker.volume.anonymous": "" });
    let volumes = [
        describe_volume("data", &Value::Null),
        describe_volume("labelled", &labelled),
        describe_volume(ANONYMOUS, &Value::Null),
        describe_volume(&ANONYMOUS.to_uppercase(), &Value::Null),
    ];
    server.answer("/volumes", json!({ "Volumes": volumes }));
    let volumes = read_snapshot(&server).unwrap().volumes;
    let anonymous: Vec<bool> = volumes.iter().map(|volume| volume.anonymous).collect();
    assert_eq!(anonymous, [false, true, true, false]);
}

#[test]
fn the_creation_date_of_a_volume_is_kept_as_it_was_written() {
    let server = FakeEngine::start("1.57");
    let mut undated = describe_volume("undated", &Value::Null);
    undated["CreatedAt"] = json!("");
    let volumes = [describe_volume("data", &Value::Null), undated];
    server.answer("/volumes", json!({ "Volumes": volumes }));
    let volumes = read_snapshot(&server).unwrap().volumes;
    let written = volumes[0].created.as_deref();
    assert_eq!(written, Some("2024-03-01T11:20:30+01:00"));
    assert_eq!(volumes[0].created_at, Some(at_second(1_709_288_430)));
    assert_eq!((&volumes[1].created, volumes[1].created_at), (&None, None));
}

#[test]
fn a_list_of_volumes_that_may_be_incomplete_says_so() {
    let server = FakeEngine::start("1.57");
    let warnings = ["driver\u{1b}[2J is gone"];
    server.answer("/volumes", json!({ "Volumes": [], "Warnings": warnings }));
    let snapshot = read_snapshot(&server).unwrap();
    assert!(snapshot.is_incomplete);
    let notes = snapshot.notes;
    assert!(notes[0].contains("may be incomplete"), "{notes:?}");
    assert!(!notes[0].contains('\u{1b}'), "{notes:?}");
}

#[test]
fn a_last_use_that_cannot_be_read_is_not_taken_for_never() {
    let read_cache = |last_used: Value| {
        let record = json!({
            "ID": "a", "InUse": false, "Shared": false, "Size": 1, "LastUsedAt": last_used
        });
        let cache = json!({ "TotalCount": 1, "Items": [record] });
        read_with_usage(Reply::Json(
            200,
            json!({ "VolumeUsage": {}, "BuildCacheUsage": cache }),
        ))
    };
    for unreadable in ["yesterday", "2024-13-01T00:00:00Z"] {
        let snapshot = read_cache(json!(unreadable));
        assert_eq!(snapshot.cache, None, "{unreadable}");
        assert_eq!(snapshot.notes.len(), 1, "{unreadable}");
    }
    for never in [json!(null), json!(""), json!("0001-01-01T00:00:00Z")] {
        let cache = read_cache(never).cache.unwrap();
        assert_eq!(cache[0].last_used, None);
    }
}
