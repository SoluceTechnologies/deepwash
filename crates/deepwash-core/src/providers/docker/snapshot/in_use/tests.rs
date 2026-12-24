use std::time::{Duration, Instant};

use bollard::models::ContainerSummary;
use serde_json::{Value, json};

use super::{settle_images, settle_networks, settle_volumes};
use crate::exec::EngineError;
use crate::model::{CancelToken, Size};
use crate::providers::docker::EngineKind;
use crate::providers::docker::snapshot::describe_container::{Described, describe_listed};
use crate::providers::docker::snapshot::folders::VolumeFolders;
use crate::providers::docker::snapshot::listed::Listed;
use crate::providers::docker::snapshot::look_up::{Clarity, look_up};
use crate::providers::docker::snapshot::public_names::name_volumes;
use crate::providers::docker::{ImageInfo, InUse, NetworkInfo, VolumeInfo};

const FEW: usize = 500;
const MANY: usize = 16 * FEW;
const LARGEST_GROWTH: f64 = 48.0;
const ROUNDS: usize = 3;

fn list<Object>(count: usize, describe: impl Fn(String) -> Object) -> Vec<Listed<Object>> {
    let names = (0..count).map(|index| format!("object-{index}-"));
    let objects = names.map(|name| Listed {
        object: describe(name),
        counted_containers: 0,
        other_users: InUse::No,
    });
    objects.collect()
}

fn list_images(count: usize) -> Vec<Listed<ImageInfo>> {
    list(count, |name| ImageInfo {
        id: format!("sha256:{name}"),
        tags: Vec::new(),
        digest_names: Vec::new(),
        is_stored_by_digest: false,
        digests: Vec::new(),
        dangling: true,
        in_use: InUse::Unknown,
        used_elsewhere: InUse::Unknown,
        size: Size::Unknown,
        shared: Size::Unknown,
        created: None,
    })
}

fn list_volumes(count: usize) -> Vec<Listed<VolumeInfo>> {
    list(count, |name| VolumeInfo {
        folder: Some(format!("/made/up/{name}/_data")),
        name,
        anonymous: false,
        in_use: InUse::Unknown,
        used_elsewhere: InUse::Unknown,
        size: Size::Unknown,
        created: None,
        created_at: None,
    })
}

fn list_networks(count: usize) -> Vec<Listed<NetworkInfo>> {
    list(count, |name| NetworkInfo {
        id: format!("id-of-{name}"),
        name,
        builtin: false,
        in_use: InUse::Unknown,
        used_elsewhere: InUse::Unknown,
    })
}

fn describe_user(index: usize) -> Value {
    let name = format!("object-{index}-");
    json!({
        "Id": name,
        "ImageID": format!("sha256:{name}"),
        "Mounts": [
            { "Type": "volume", "Name": name },
            { "Type": "bind", "Source": format!("/made/up/{name}/_data/inside") },
            { "Type": "bind", "Source": format!("/srv/{name}") },
            { "Type": "image", "Name": format!("sha256:{name}") }
        ],
        "NetworkSettings": { "Networks": {
            name.clone(): { "NetworkID": format!("id-of-{name}") }
        } }
    })
}

fn list_containers(count: usize) -> Vec<Described> {
    let answers = (0..count).map(describe_user);
    let containers = answers.map(|answer| {
        let container: ContainerSummary = serde_json::from_value(answer).unwrap();
        describe_listed(container, EngineKind::Docker).unwrap()
    });
    containers.collect()
}

fn measure<Object>(
    list: impl Fn(usize) -> Vec<Listed<Object>>,
    settle: impl Fn(Vec<Listed<Object>>, &mut [Described]),
    count: usize,
) -> Duration {
    let (objects, mut containers) = (list(count), list_containers(count));
    let start = Instant::now();
    settle(objects, &mut containers);
    start.elapsed()
}

fn assert_cheap<Object>(
    kind: &str,
    list: impl Fn(usize) -> Vec<Listed<Object>>,
    settle: impl Fn(Vec<Listed<Object>>, &mut [Described]),
) {
    let measure_growth = |_| {
        let few = measure(&list, &settle, FEW);
        measure(&list, &settle, MANY).as_secs_f64() / few.as_secs_f64()
    };
    let is_cheap = (0..ROUNDS)
        .map(measure_growth)
        .any(|growth| growth < LARGEST_GROWTH);
    assert!(
        is_cheap,
        "{kind}: more than {LARGEST_GROWTH} times in each round"
    );
}

#[test]
fn sixteen_times_more_images_do_not_cost_the_square() {
    assert_cheap("images", list_images, |images, containers| {
        settle_images(images, &[], containers, &CancelToken::new()).unwrap();
    });
}

#[test]
fn sixteen_times_more_volumes_do_not_cost_the_square() {
    assert_cheap("volumes", list_volumes, |volumes, containers| {
        settle_volumes(volumes, containers, &CancelToken::new()).unwrap();
    });
}

#[test]
fn sixteen_times_more_networks_do_not_cost_the_square() {
    assert_cheap("networks", list_networks, |networks, containers| {
        settle_networks(
            networks,
            containers,
            EngineKind::Docker,
            &CancelToken::new(),
        )
        .unwrap();
    });
}

#[test]
fn a_cancel_stops_the_look_up_of_every_kind() {
    let cancel = CancelToken::new();
    cancel.cancel();
    let mut containers = list_containers(1);
    let kind = EngineKind::Docker;
    let errors = [
        settle_images(list_images(1), &[], &mut containers, &cancel).err(),
        settle_volumes(list_volumes(1), &mut containers, &cancel).err(),
        settle_networks(list_networks(1), &mut containers, kind, &cancel).err(),
    ];
    assert_eq!(errors, [const { Some(EngineError::Cancelled) }; 3]);
}

#[test]
fn a_cancel_stops_the_naming_of_the_volumes() {
    let (volumes, mut containers) = (list_volumes(1), list_containers(1));
    let folders = VolumeFolders::read(&volumes);
    let cancel = CancelToken::new();
    let mounted = containers.iter().map(|container| &container.uses.folders);
    let find = |written: &str| folders.find_sharing(written);
    let mounted = look_up(mounted, volumes.len(), find, |_| Clarity::Clear, &cancel).unwrap();
    cancel.cancel();
    let stopped = name_volumes(&mut containers, &volumes, &mounted, &cancel);
    assert_eq!(stopped, Err(EngineError::Cancelled));
}
