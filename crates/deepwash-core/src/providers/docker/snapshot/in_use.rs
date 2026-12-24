use super::describe_container::Described;
use super::facts::{ContainerInfo, ImageInfo, NetworkInfo, VolumeInfo};
use super::listed::Listed;
use super::look_up::look_up;
use super::names::{has_image_identifier, has_network_name, has_volume_name, shares_its_folder};
use super::public_names::{name_images, name_networks, name_volumes};
use super::settle::{Settled, settle};
use crate::providers::docker::{EngineKind, podman};

pub fn settle_images(
    images: Vec<Listed<ImageInfo>>,
    containers: &mut [Described],
) -> Settled<ImageInfo> {
    let own = containers.iter().map(|container| &container.uses.own_image);
    let own = look_up(own, &images, has_image_identifier, |_| false);
    let mounted = containers.iter();
    let mounted = mounted.map(|container| &container.uses.mounted_images);
    let mounted = look_up(mounted, &images, has_image_identifier, |_| false);
    name_images(containers, &images, &own);
    settle(images, &own, Some(&mounted))
}

pub fn settle_volumes(
    volumes: Vec<Listed<VolumeInfo>>,
    containers: &mut [Described],
) -> Settled<VolumeInfo> {
    let named = containers.iter().map(|container| &container.uses.volumes);
    let named = look_up(named, &volumes, has_volume_name, |_| false);
    let folders = containers.iter().map(|container| &container.uses.folders);
    let folders = look_up(folders, &volumes, shares_its_folder, |_| true);
    name_volumes(containers, &volumes, &folders);
    settle(volumes, &named, Some(&folders))
}

pub fn settle_networks(
    networks: Vec<Listed<NetworkInfo>>,
    containers: &mut [Described],
    kind: EngineKind,
) -> Settled<NetworkInfo> {
    let is_mode = |written: &str| podman::is_mode_without_a_network(kind, written);
    let named = containers.iter().map(|container| &container.uses.networks);
    let named = look_up(named, &networks, has_network_name, is_mode);
    name_networks(containers, &networks, &named, is_mode);
    settle(networks, &named, None)
}

pub fn identifies_its_images(container: &ContainerInfo, kind: EngineKind) -> bool {
    let knows_its_own = container.image_id.is_some() || podman::runs_without_image(kind, container);
    let mounted = container.mounted_images.as_ref();
    let knows_the_mounted =
        mounted.is_some_and(|images| images.iter().all(|image| image.id.is_some()));
    knows_its_own && knows_the_mounted
}
