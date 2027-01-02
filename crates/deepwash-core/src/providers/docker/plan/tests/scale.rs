use std::time::Instant;

use super::fixtures::*;
use crate::providers::docker::{
    ContainerInfo, ContainerState, InUse, Snapshot, UsedNames, VolumeInfo,
};

const FEW: usize = 1_000;
const MANY: usize = 16 * FEW;
const LARGEST_GROWTH: f64 = 48.0;
const ROUNDS: usize = 3;

fn describe_engine_with(count: usize) -> Snapshot {
    let names = || (0..count).map(|index| format!("object-{index}"));
    let containers = names().map(|name| ContainerInfo {
        image_id: Some(name.clone()),
        volumes: UsedNames::all(vec![name.clone(), "shared".into()]),
        networks: UsedNames::all(vec![name.clone()]),
        ..describe_container(&name, ContainerState::Exited)
    });
    let shared = VolumeInfo {
        in_use: InUse::Yes,
        ..describe_volume("shared")
    };
    let volumes = names().map(|name| describe_volume(&name));
    Snapshot {
        containers: containers.collect(),
        images: names().map(|name| describe_dangling_image(&name)).collect(),
        volumes: volumes.chain([shared]).collect(),
        networks: names().map(|name| describe_network(&name)).collect(),
        cache: Some(names().map(|name| describe_record(&name, 30)).collect()),
        ..describe_engine()
    }
}

fn measure_growth(few: &Snapshot, many: &Snapshot) -> f64 {
    let [few, many] = [few, many].map(|snapshot| {
        let start = Instant::now();
        list_ticked(&plan(snapshot));
        start.elapsed()
    });
    many.as_secs_f64() / few.as_secs_f64()
}

#[test]
fn sixteen_times_more_objects_do_not_cost_the_square() {
    let (few, many) = (describe_engine_with(FEW), describe_engine_with(MANY));
    let mut rounds = (0..ROUNDS).map(|_| measure_growth(&few, &many));
    let is_cheap = rounds.any(|growth| growth < LARGEST_GROWTH);
    assert!(is_cheap, "more than {LARGEST_GROWTH} times in each round");
}

#[test]
fn a_volume_of_every_container_waits_for_all_of_them() {
    let plan = plan(&describe_engine_with(FEW));
    assert_eq!(plan.items.len(), 4 * FEW + 2);
    let shared = find(&plan, "volume:shared@default");
    assert_eq!(shared.blocked_by.len(), FEW);
}
