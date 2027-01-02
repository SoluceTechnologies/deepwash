use std::collections::HashMap;

use super::fake_engine::FakeEngine;
use super::fixtures::{Applied, Workshop};
use crate::model::{LastRun, Selection};
use crate::providers::docker::plan::tests::fixtures::{
    days_ago, describe_container, describe_dangling_image, describe_endpoint, describe_engine,
    describe_network, describe_record, describe_volume, list_ticked, plan,
};
use crate::providers::docker::{
    ContainerInfo, ContainerState, ImageInfo, InUse, Snapshot, UsedNames,
};
use crate::safety::LiveState;

const CONTAINER: &str = "container:web@default";
const THE_OLDER_RECORDS: &str = "cache unused since 2025-12-17 09:29 UTC";
const USED_BY_THE_CONTAINER: [&str; 3] = [
    "image:sha256:app@default",
    "network:shop@default",
    "volume:data@default",
];

fn list_engine() -> Workshop {
    list_engine_named("default")
}

fn list_engine_named(name: &str) -> Workshop {
    let mut workshop = Workshop::new();
    workshop.plan = plan(&Snapshot {
        endpoint: describe_endpoint(name),
        containers: vec![ContainerInfo {
            volumes: UsedNames::all(vec!["data".into()]),
            networks: UsedNames::all(vec!["shop".into()]),
            ..describe_container("web", ContainerState::Exited)
        }],
        images: vec![
            ImageInfo {
                in_use: InUse::Yes,
                ..describe_dangling_image("sha256:app")
            },
            describe_dangling_image("sha256:old"),
        ],
        volumes: vec![describe_volume("data")],
        networks: vec![describe_network("shop")],
        cache: Some(vec![describe_record("a", 1), describe_record("b", 30)]),
        ..describe_engine()
    });
    workshop
}

fn describe_live_engine() -> FakeEngine {
    let created = Some("2025-10-01T10:00:00Z".to_string());
    FakeEngine {
        address: Some(describe_endpoint("default").host),
        creation_of_volume: HashMap::from([("data".into(), created)]),
        states: HashMap::from([("web".into(), LiveState::Stopped(describe_last_run()))]),
        ..FakeEngine::default()
    }
}

fn describe_last_run() -> LastRun {
    LastRun::Ended {
        started: days_ago(31),
        finished: days_ago(30),
    }
}

fn apply_every_item(workshop: &Workshop, engine: &FakeEngine) -> Applied {
    let items = workshop.plan.items.iter();
    let ids: Vec<String> = items.map(|item| item.id.clone()).collect();
    let mut selection = Selection::default();
    assert!(selection.tick_what_may_go(&workshop.plan, &ids).is_empty());
    engine.hold_objects_of(&workshop.plan);
    workshop.apply_selection(&selection, Some(engine), |_| {})
}

#[test]
fn what_is_ticked_by_default_is_all_that_goes() {
    let workshop = list_engine();
    assert_eq!(list_ticked(&workshop.plan).len(), 3);
    let engine = describe_live_engine();
    let selection = Selection::preselected(&workshop.plan);
    engine.hold_objects_of(&workshop.plan);
    workshop.apply_selection(&selection, Some(&engine), |_| {});
    assert_eq!(
        engine.list_removals(),
        ["container web", "image sha256:old", THE_OLDER_RECORDS]
    );
}

#[test]
fn everything_goes_in_an_order_that_the_engine_accepts() {
    let engine = describe_live_engine();
    let applied = apply_every_item(&list_engine(), &engine);
    assert_eq!(applied.report.removed, 7);
    assert_eq!(
        engine.list_removals(),
        [
            "container web",
            "image sha256:app",
            "image sha256:old",
            "network shop",
            "volume data",
            THE_OLDER_RECORDS,
            "cache every unused record"
        ]
    );
}

#[test]
fn what_a_restarted_container_uses_stays_with_it() {
    let engine = FakeEngine {
        states: HashMap::from([("web".into(), LiveState::Running)]),
        ..describe_live_engine()
    };
    let applied = apply_every_item(&list_engine(), &engine);
    assert!(applied.explain_skip(CONTAINER).contains("is running"));
    for id in USED_BY_THE_CONTAINER {
        assert!(applied.explain_skip(id).contains("'name-of-web'"), "{id}");
    }
    assert_eq!(applied.report.removed, 3);
}

#[test]
fn newer_records_stay_when_the_older_ones_did_not_go() {
    let engine = FakeEngine {
        refused: vec!["unused since 2025-12-17 09:29 UTC".into()],
        ..describe_live_engine()
    };
    let applied = apply_every_item(&list_engine(), &engine);
    let reason = applied.explain_skip("build_cache:newer@default");
    assert!(reason.contains("must go first"), "{reason}");
}

#[test]
fn of_two_engines_only_the_connected_one_loses_something() {
    let mut workshop = list_engine();
    let other = list_engine_named("other").plan.items;
    let ids_of_other: Vec<String> = other.iter().map(|item| item.id.clone()).collect();
    workshop.plan.items.extend(other);
    let engine = describe_live_engine();
    let applied = apply_every_item(&workshop, &engine);
    assert_eq!(applied.report.removed, 7);
    for id in ids_of_other {
        applied.explain_skip(&id);
    }
    let mut removals = engine.list_removals();
    let count = removals.len();
    removals.sort();
    removals.dedup();
    assert_eq!((count, removals.len()), (7, 7));
}
