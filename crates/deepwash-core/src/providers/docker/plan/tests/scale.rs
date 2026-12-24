use std::time::{Duration, Instant};

use super::fixtures::*;
use crate::providers::docker::{ContainerInfo, ContainerState, InUse, Snapshot, VolumeInfo};

const COUNT: usize = 10_000;
const LONGEST: Duration = Duration::from_secs(5);

#[test]
fn ten_thousand_objects_of_each_kind_stay_cheap() {
    let names = || (0..COUNT).map(|index| format!("object-{index}"));
    let containers = names().map(|name| ContainerInfo {
        image_id: Some(name.clone()),
        volumes: Some(vec![name.clone(), "shared".into()]),
        ..describe_container(&name, ContainerState::Exited)
    });
    let mut snapshot = Snapshot {
        containers: containers.collect(),
        images: names().map(|name| describe_dangling_image(&name)).collect(),
        volumes: names().map(|name| describe_volume(&name)).collect(),
        networks: names().map(|name| describe_network(&name)).collect(),
        cache: Some(names().map(|name| describe_record(&name, 30)).collect()),
        ..describe_engine()
    };
    snapshot.volumes.push(VolumeInfo {
        in_use: InUse::Yes,
        ..describe_volume("shared")
    });
    let start = Instant::now();
    let plan = plan(&snapshot);
    assert_eq!(list_ticked(&plan).len(), COUNT + 1);
    let elapsed = start.elapsed();
    assert!(elapsed < LONGEST, "{elapsed:?}");
    assert_eq!(plan.items.len(), 4 * COUNT + 2);
    let shared = find(&plan, "volume:shared@default");
    assert_eq!(shared.blocked_by.len(), COUNT);
}
