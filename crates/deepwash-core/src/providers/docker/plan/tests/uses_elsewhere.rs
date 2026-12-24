use super::fixtures::*;
use crate::model::Target;
use crate::providers::docker::{
    ContainerInfo, ContainerState, ImageInfo, InUse, NetworkInfo, Snapshot, UsedNames, VolumeInfo,
};

const OBJECTS: [&str; 3] = [
    "image:sha256:app@default",
    "network:shop@default",
    "volume:data@default",
];

fn describe_objects(used_elsewhere: InUse, state: ContainerState) -> Snapshot {
    Snapshot {
        containers: vec![ContainerInfo {
            volumes: UsedNames::all(vec!["data".into()]),
            networks: UsedNames::all(vec!["shop".into()]),
            ..describe_container("one", state)
        }],
        images: vec![ImageInfo {
            in_use: InUse::Yes,
            used_elsewhere,
            ..describe_dangling_image("sha256:app")
        }],
        volumes: vec![VolumeInfo {
            in_use: InUse::Yes,
            used_elsewhere,
            ..describe_volume("data")
        }],
        networks: vec![NetworkInfo {
            in_use: InUse::Yes,
            used_elsewhere,
            ..describe_network("shop")
        }],
        ..describe_engine()
    }
}

#[test]
fn what_a_stopped_container_shares_with_something_unlisted_is_protected() {
    let plan = plan(&describe_objects(InUse::Yes, ContainerState::Exited));
    for id in OBJECTS {
        let reason = read_protection(find(&plan, id));
        assert!(
            reason.contains("other than the containers in this list"),
            "{id}: {reason}"
        );
        assert_eq!(find(&plan, id).blocked_by, ["container:one@default"]);
    }
}

#[test]
fn a_doubt_about_other_users_stays_beside_a_stopped_container() {
    let plan = plan(&describe_objects(InUse::Unknown, ContainerState::Exited));
    for id in OBJECTS {
        assert_not_ticked(&plan, id, "whether something else uses it too");
        assert_not_ticked(&plan, id, "name-of-one");
    }
}

#[test]
fn another_user_is_not_called_unlisted_when_a_container_is_not_clear() {
    let mut snapshot = describe_objects(InUse::Yes, ContainerState::Exited);
    mark_unclear_containers(&mut snapshot, list_unclear_containers()[0]);
    let plan = plan(&snapshot);
    for id in OBJECTS {
        let reason = read_protection(find(&plan, id));
        assert!(
            reason.contains("maybe a container in this list"),
            "{id}: {reason}"
        );
    }
}

#[test]
fn a_running_container_is_named_before_something_unlisted() {
    let plan = plan(&describe_objects(InUse::Yes, ContainerState::Running));
    for id in OBJECTS {
        let reason = read_protection(find(&plan, id));
        assert!(reason.contains("name-of-one"), "{id}: {reason}");
    }
}

#[test]
fn the_target_keeps_the_doubt_that_was_shown() {
    for shown in [InUse::No, InUse::Unknown, InUse::Yes] {
        let plan = plan(&describe_objects(shown, ContainerState::Exited));
        for id in OBJECTS {
            let Target::Docker { used_elsewhere, .. } = &find(&plan, id).target else {
                panic!("{id} is no container object");
            };
            assert_eq!(*used_elsewhere, shown, "{id}");
        }
    }
}
