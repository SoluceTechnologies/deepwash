use super::fixtures::*;
use crate::model::{Plan, Risk, Selection, State};
use crate::providers::docker::plan::build;
use crate::providers::docker::{ContainerInfo, ImageInfo, InUse, Snapshot, UsedNames, VolumeInfo};

fn describe_full_engine() -> Snapshot {
    let containers = EVERY_STATE.map(|state| ContainerInfo {
        volumes: UsedNames::all(vec!["data".into()]),
        networks: UsedNames::all(vec!["shop".into()]),
        ..describe_container(&format!("{state:?}").to_lowercase(), state)
    });
    Snapshot {
        containers: containers.into(),
        images: vec![
            describe_tagged_image("sha256:app", &["app:1"]),
            describe_dangling_image("sha256:old"),
            ImageInfo {
                in_use: InUse::Yes,
                ..describe_dangling_image("sha256:elsewhere")
            },
        ],
        volumes: vec![
            describe_volume("data"),
            VolumeInfo {
                in_use: InUse::Unknown,
                ..describe_volume("uncertain")
            },
        ],
        networks: vec![describe_network("shop")],
        cache: Some(vec![describe_record("a", 1), describe_record("b", 30)]),
        ..describe_engine()
    }
}

fn plan_everything() -> Plan {
    build(&describe_full_engine(), now(), &EVERYTHING)
}

#[test]
fn all_includes_running_containers() {
    let plan = plan_everything();
    assert_eq!(plan.items.len(), 16);
    for item in &plan.items {
        assert_eq!(item.state, State::Available, "{}", item.id);
        assert!(item.preselected, "{}", item.id);
    }
    let ids: Vec<String> = plan.items.iter().map(|item| item.id.clone()).collect();
    let mut selection = Selection::preselected(&plan);
    assert!(selection.tick_what_may_go(&plan, &ids).is_empty());
    assert!(plan.items.iter().all(|item| selection.holds(item)));
}

#[test]
fn all_never_ticks_data_by_itself() {
    let plan = plan_everything();
    let ticked = list_ticked(&plan);
    assert!(!ticked.is_empty());
    for id in ticked {
        assert_ne!(find(&plan, id).risk, Risk::Data, "{id}");
    }
}

#[test]
fn all_still_says_what_is_running_or_in_use() {
    let plan = plan_everything();
    for (id, expected) in [
        ("container:running@default", "it is running"),
        ("image:sha256:app@default", "uses it and is paused"),
        (
            "image:sha256:elsewhere@default",
            "other than the containers in this list",
        ),
    ] {
        let mut reasons = find(&plan, id).list_reasons_not_ticked();
        assert!(reasons.any(|reason| reason.contains(expected)), "{id}");
    }
}

#[test]
fn all_keeps_the_order_of_removal() {
    let plan = plan_everything();
    let volume = find(&plan, "volume:data@default");
    assert_eq!(volume.blocked_by.len(), EVERY_STATE.len());
}

#[test]
fn an_empty_engine_gives_an_empty_plan() {
    for options in [DEFAULTS, EVERYTHING] {
        assert_eq!(build(&describe_engine(), now(), &options), Plan::default());
    }
}

#[test]
fn what_is_ticked_has_no_reason_against_it_and_the_rest_has_one() {
    let plan = plan(&describe_full_engine());
    let ticked = list_ticked(&plan);
    assert_eq!(
        ticked,
        [
            "container:exited@default",
            "image:sha256:old@default",
            "build_cache:older@default"
        ]
    );
    for item in &plan.items {
        let is_free_of_doubt = item.list_reasons_not_ticked().next().is_none();
        let is_ticked = ticked.contains(&item.id.as_str());
        let is_available = item.state == State::Available;
        assert_eq!(is_ticked, is_free_of_doubt && is_available, "{}", item.id);
    }
}
