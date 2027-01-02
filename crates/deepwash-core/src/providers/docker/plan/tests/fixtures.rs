use std::time::{Duration, SystemTime, UNIX_EPOCH};

use crate::model::{Item, Plan, Selection, Size, State};
use crate::providers::docker::address::Address;
use crate::providers::docker::endpoint::Access;
use crate::providers::docker::plan::{DockerOpts, build};
use crate::providers::docker::{
    CacheInfo, ContainerInfo, ContainerState, Endpoint, EngineKind, ImageInfo, InUse, NetworkInfo,
    Snapshot, UnclearContainers, UnclearOfEachKind, UsedNames, VolumeInfo,
};

pub const DEFAULTS: DockerOpts = DockerOpts {
    stopped_days: 7,
    cache_days: 7,
    all: false,
};
pub const EVERYTHING: DockerOpts = DockerOpts {
    all: true,
    ..DEFAULTS
};
pub const EVERY_STATE: [ContainerState; 8] = [
    ContainerState::Created,
    ContainerState::Running,
    ContainerState::Paused,
    ContainerState::Restarting,
    ContainerState::Removing,
    ContainerState::Exited,
    ContainerState::Dead,
    ContainerState::Unknown,
];
pub const ACTIVE_STATES: [ContainerState; 4] = [
    ContainerState::Running,
    ContainerState::Paused,
    ContainerState::Restarting,
    ContainerState::Removing,
];

pub fn now() -> SystemTime {
    UNIX_EPOCH + Duration::from_secs(1_766_570_400)
}

pub fn days_ago(days: u64) -> Option<SystemTime> {
    Some(now() - Duration::from_secs(days * 86_400))
}

pub fn describe_endpoint(name: &str) -> Endpoint {
    let path = format!("/made/up/{name}.sock");
    Endpoint {
        name: name.into(),
        host: format!("unix://{path}"),
        kind: EngineKind::Docker,
        local: true,
        access: Access {
            address: Address::Socket(path),
            certificates: None,
        },
    }
}

pub fn describe_engine() -> Snapshot {
    Snapshot {
        endpoint: describe_endpoint("default"),
        engine_identity: Some("made-up".into()),
        objection: None,
        engine_time: Some(now()),
        containers: Vec::new(),
        images: Vec::new(),
        volumes: Vec::new(),
        networks: Vec::new(),
        cache: Some(Vec::new()),
        unclear_containers: UnclearOfEachKind::default(),
        notes: Vec::new(),
        is_incomplete: false,
    }
}

pub fn mark_unclear_containers(snapshot: &mut Snapshot, unclear: UnclearContainers) {
    snapshot.unclear_containers = UnclearOfEachKind {
        images: unclear,
        volumes: unclear,
        networks: unclear,
    };
}

pub fn list_unclear_containers() -> [UnclearContainers; 2] {
    [(1, 0), (0, 1)].map(
        |(saying_too_little, naming_something_unlisted)| UnclearContainers {
            saying_too_little,
            naming_something_unlisted,
        },
    )
}

pub fn describe_container(id: &str, state: ContainerState) -> ContainerInfo {
    ContainerInfo {
        id: id.into(),
        name: format!("name-of-{id}"),
        image: Some("app:1".into()),
        image_id: Some("sha256:app".into()),
        state,
        started_at: days_ago(31),
        finished_at: days_ago(30),
        writable_bytes: Size::Exact(100),
        volumes: UsedNames::all(Vec::new()),
        mounted_images: UsedNames::all(Vec::new()),
        networks: UsedNames::all(Vec::new()),
        compose_project: None,
    }
}

pub fn describe_dangling_image(id: &str) -> ImageInfo {
    ImageInfo {
        id: id.into(),
        tags: Vec::new(),
        digest_names: Vec::new(),
        is_stored_by_digest: false,
        digests: Vec::new(),
        dangling: true,
        in_use: InUse::No,
        used_elsewhere: InUse::No,
        size: Size::Exact(900),
        shared: Size::Exact(400),
        created: days_ago(60),
    }
}

pub fn describe_tagged_image(id: &str, tags: &[&str]) -> ImageInfo {
    ImageInfo {
        tags: tags.iter().map(ToString::to_string).collect(),
        dangling: false,
        ..describe_dangling_image(id)
    }
}

pub fn describe_volume(name: &str) -> VolumeInfo {
    VolumeInfo {
        name: name.into(),
        folder: None,
        anonymous: false,
        in_use: InUse::No,
        used_elsewhere: InUse::No,
        size: Size::Exact(50),
        created: Some("2025-10-01T10:00:00Z".into()),
        created_at: days_ago(84),
    }
}

pub fn describe_network(id: &str) -> NetworkInfo {
    NetworkInfo {
        id: id.into(),
        name: format!("name-of-{id}"),
        builtin: false,
        in_use: InUse::No,
        used_elsewhere: InUse::No,
    }
}

pub fn describe_record(id: &str, days: u64) -> CacheInfo {
    CacheInfo {
        id: id.into(),
        size: Size::Exact(10),
        in_use: false,
        shared: false,
        last_used: days_ago(days),
        created: days_ago(days),
    }
}

pub fn plan(snapshot: &Snapshot) -> Plan {
    build(snapshot, &DEFAULTS)
}

pub fn plan_containers(containers: Vec<ContainerInfo>) -> Plan {
    plan(&Snapshot {
        containers,
        ..describe_engine()
    })
}

pub fn list_ticked(plan: &Plan) -> Vec<&str> {
    let selection = Selection::preselected(plan);
    let ticked = plan.items.iter().filter(|item| selection.holds(item));
    ticked.map(|item| item.id.as_str()).collect()
}

pub fn find<'plan>(plan: &'plan Plan, id: &str) -> &'plan Item {
    let known = || plan.items.iter().map(|item| &item.id).collect::<Vec<_>>();
    let mut found = plan.items.iter().filter(|item| item.id == id);
    found
        .next()
        .unwrap_or_else(|| panic!("{id} is not in {:?}", known()))
}

pub fn read_protection(item: &Item) -> &str {
    match &item.state {
        State::Protected(reason) => &reason.text,
        other => panic!("{} is not protected: {other:?}", item.id),
    }
}

pub fn assert_not_ticked(plan: &Plan, id: &str, expected_reason: &str) {
    let item = find(plan, id);
    assert_eq!(item.state, State::Available, "{id}");
    assert!(!list_ticked(plan).contains(&id), "{id} is ticked");
    let reasons: Vec<&str> = item.list_reasons_not_ticked().collect();
    let is_given = reasons
        .iter()
        .any(|reason| reason.contains(expected_reason));
    assert!(is_given, "{id}: {expected_reason:?} is not in {reasons:?}");
}

pub fn read_detail<'plan>(item: &'plan Item, name: &str) -> Option<&'plan str> {
    let mut details = item.details.iter().filter(|(known, _)| known == name);
    details.next().map(|(_, value)| value.as_str())
}
