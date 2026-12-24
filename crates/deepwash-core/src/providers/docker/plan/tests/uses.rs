use super::fixtures::*;
use crate::model::{Item, Plan, Selection, State};
use crate::providers::docker::{
    ContainerInfo, ContainerState, ImageInfo, InUse, MountedImage, NetworkInfo, Snapshot,
    UsedNames, VolumeInfo,
};

const OBJECTS: [&str; 3] = [
    "image:sha256:app@default",
    "network:shop@default",
    "volume:data@default",
];

fn describe_user(id: &str, state: ContainerState) -> ContainerInfo {
    ContainerInfo {
        volumes: UsedNames::all(vec!["data".into()]),
        networks: UsedNames::all(vec!["name-of-shop".into(), "shop".into()]),
        ..describe_container(id, state)
    }
}

fn describe_objects(in_use: InUse, containers: Vec<ContainerInfo>) -> Snapshot {
    Snapshot {
        containers,
        images: vec![ImageInfo {
            in_use,
            ..describe_dangling_image("sha256:app")
        }],
        volumes: vec![VolumeInfo {
            in_use,
            ..describe_volume("data")
        }],
        networks: vec![NetworkInfo {
            in_use,
            ..describe_network("shop")
        }],
        ..describe_engine()
    }
}

fn plan_used_by(states: &[(&str, ContainerState)]) -> Plan {
    let describe = |(id, state): &(&str, ContainerState)| describe_user(id, *state);
    let users = states.iter().map(describe).collect();
    plan(&describe_objects(InUse::Yes, users))
}

#[test]
fn image_in_use_is_blocked_by_its_containers() {
    let states = [
        ("first", ContainerState::Exited),
        ("second", ContainerState::Created),
    ];
    let plan = plan_used_by(&states);
    for id in OBJECTS {
        assert_not_ticked(&plan, id, "name-of-first, name-of-second");
        assert_eq!(
            find(&plan, id).blocked_by,
            ["container:first@default", "container:second@default"]
        );
        let users = read_detail(find(&plan, id), "Used by");
        assert_eq!(users, Some("name-of-first, name-of-second"));
    }
}

#[test]
fn one_active_container_protects_what_a_stopped_one_uses_too() {
    let words = ["running", "paused", "restarting", "being removed"];
    for (active, words) in ACTIVE_STATES.into_iter().zip(words) {
        let plan = plan_used_by(&[("first", ContainerState::Exited), ("second", active)]);
        let expected = format!("container 'name-of-second' uses it and is {words}");
        for id in OBJECTS {
            assert_eq!(read_protection(find(&plan, id)), expected);
        }
    }
}

#[test]
fn a_container_that_may_go_blocks_and_the_others_protect() {
    for state in EVERY_STATE {
        let plan = plan_used_by(&[("one", state)]);
        let container = &find(&plan, "container:one@default").state;
        for id in OBJECTS {
            let is_available = find(&plan, id).state == State::Available;
            assert_eq!(is_available, *container == State::Available, "{state:?}");
        }
    }
}

#[test]
fn what_something_unlisted_uses_is_protected() {
    let plan = plan(&describe_objects(InUse::Yes, Vec::new()));
    for id in OBJECTS {
        let reason = read_protection(find(&plan, id));
        assert!(
            reason.contains("other than the containers in this list"),
            "{reason}"
        );
    }
}

#[test]
fn an_unknown_use_is_listed_and_not_ticked() {
    let plan = plan(&describe_objects(InUse::Unknown, Vec::new()));
    for id in OBJECTS {
        assert_not_ticked(&plan, id, "whether something uses it");
    }
}

#[test]
fn a_container_counts_even_when_the_object_says_that_nothing_uses_it() {
    for in_use in [InUse::No, InUse::Unknown] {
        let running = vec![describe_user("one", ContainerState::Running)];
        let plan = plan(&describe_objects(in_use, running));
        for id in OBJECTS {
            read_protection(find(&plan, id));
        }
    }
}

#[test]
fn volume_of_stopped_container_is_blocked_by_it() {
    let plan = plan_used_by(&[("one", ContainerState::Exited)]);
    let volume = "volume:data@default".to_string();
    assert_eq!(find(&plan, &volume).blocked_by, ["container:one@default"]);
    let mut selection = Selection::default();
    let alone = std::slice::from_ref(&volume);
    assert_eq!(selection.tick_what_may_go(&plan, alone).len(), 1);
    let both = ["container:one@default".to_string(), volume];
    assert!(selection.tick_what_may_go(&plan, &both).is_empty());
}

#[test]
fn an_image_mounted_by_its_identifier_waits_for_that_container() {
    let mounted = MountedImage {
        name: "tools".into(),
        id: Some("sha256:app".into()),
    };
    let container = ContainerInfo {
        image_id: Some("sha256:other".into()),
        mounted_images: UsedNames::all(vec![mounted]),
        ..describe_container("one", ContainerState::Exited)
    };
    let plan = plan(&describe_objects(InUse::Yes, vec![container]));
    let image = find(&plan, "image:sha256:app@default");
    assert_eq!(image.blocked_by, ["container:one@default"]);
}

#[test]
fn a_network_is_recognised_by_its_name_or_its_identifier() {
    for written in ["shop", "name-of-shop"] {
        let container = ContainerInfo {
            networks: UsedNames::all(vec![written.into()]),
            ..describe_container("one", ContainerState::Running)
        };
        let plan = plan(&describe_objects(InUse::Yes, vec![container]));
        let reason = read_protection(find(&plan, "network:shop@default"));
        assert!(reason.contains("name-of-one"), "{written}: {reason}");
    }
}

#[test]
fn a_use_beside_a_container_that_is_not_clear_is_not_called_unlisted() {
    for unclear in list_unclear_containers() {
        let mut snapshot = describe_objects(InUse::Yes, Vec::new());
        mark_unclear_containers(&mut snapshot, unclear);
        let plan = plan(&snapshot);
        for id in OBJECTS {
            let reason = read_protection(find(&plan, id));
            assert!(
                reason.contains("maybe a container in this list"),
                "{reason}"
            );
        }
    }
}

#[test]
fn a_container_whose_uses_are_not_clear_is_mentioned() {
    for unclear in list_unclear_containers() {
        let users = vec![describe_user("one", ContainerState::Exited)];
        let mut snapshot = describe_objects(InUse::Yes, users);
        mark_unclear_containers(&mut snapshot, unclear);
        let plan = plan(&snapshot);
        for id in OBJECTS {
            assert_not_ticked(&plan, id, "its users may not all be known");
        }
    }
}

#[test]
fn a_long_list_of_users_is_shortened_and_blocks_whole() {
    let states: Vec<String> = (10..30).map(|index| format!("user-{index}")).collect();
    let users = states.iter();
    let users = users.map(|id| describe_user(id, ContainerState::Exited));
    let plan = plan(&describe_objects(InUse::Yes, users.collect()));
    let image: &Item = find(&plan, "image:sha256:app@default");
    assert_eq!(image.blocked_by.len(), 20);
    let shown = read_detail(image, "Used by").unwrap();
    assert!(shown.ends_with("name-of-user-14 and 15 more"), "{shown}");
}
