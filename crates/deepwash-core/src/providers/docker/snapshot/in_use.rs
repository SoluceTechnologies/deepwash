use super::describe_container::Described;
use super::facts::{ContainerInfo, ImageInfo, NetworkInfo, VolumeInfo};
use super::folders::VolumeFolders;
use super::listed::Listed;
use super::look_up::look_up;
use super::names::{ImageNames, NetworkNames, read_volume_names};
use super::public_names::{name_images, name_networks, name_volumes};
use super::settle::{Settled, settle};
use crate::exec::EngineError;
use crate::model::CancelToken;
use crate::providers::docker::{EngineKind, podman};

pub fn settle_images(
    images: Vec<Listed<ImageInfo>>,
    containers: &mut [Described],
    cancel: &CancelToken,
) -> Result<Settled<ImageInfo>, EngineError> {
    let names = ImageNames::read(&images);
    let find = |written: &str| names.find(written);
    let own = containers.iter().map(|container| &container.uses.own_image);
    let own = look_up(own, images.len(), find, |_| false, cancel)?;
    let mounted = containers.iter();
    let mounted = mounted.map(|container| &container.uses.mounted_images);
    let mounted = look_up(mounted, images.len(), find, |_| false, cancel)?;
    name_images(containers, &images, &names, &own);
    Ok(settle(images, &own, Some(&mounted)))
}

pub fn settle_volumes(
    volumes: Vec<Listed<VolumeInfo>>,
    containers: &mut [Described],
    cancel: &CancelToken,
) -> Result<Settled<VolumeInfo>, EngineError> {
    let names = read_volume_names(&volumes);
    let find = |written: &str| names.find(written).collect();
    let named = containers.iter().map(|container| &container.uses.volumes);
    let named = look_up(named, volumes.len(), find, |_| false, cancel)?;
    let folders = VolumeFolders::read(&volumes);
    let find = |written: &str| folders.find_sharing(written);
    let mounted = containers.iter().map(|container| &container.uses.folders);
    let mounted = look_up(mounted, volumes.len(), find, |_| true, cancel)?;
    name_volumes(containers, &volumes, &mounted, cancel)?;
    Ok(settle(volumes, &named, Some(&mounted)))
}

pub fn settle_networks(
    networks: Vec<Listed<NetworkInfo>>,
    containers: &mut [Described],
    kind: EngineKind,
    cancel: &CancelToken,
) -> Result<Settled<NetworkInfo>, EngineError> {
    let is_mode = |written: &str| podman::is_mode_without_a_network(kind, written);
    let names = NetworkNames::read(&networks);
    let find = |written: &str| names.find(written);
    let named = containers.iter().map(|container| &container.uses.networks);
    let named = look_up(named, networks.len(), find, is_mode, cancel)?;
    name_networks(containers, &networks, &named, is_mode);
    Ok(settle(networks, &named, None))
}

pub fn identifies_its_images(container: &ContainerInfo, kind: EngineKind) -> bool {
    let knows_its_own = container.image_id.is_some() || podman::runs_without_image(kind, container);
    let mounted = &container.mounted_images;
    let knows_the_mounted = mounted.known.iter().all(|image| image.id.is_some());
    knows_its_own && knows_the_mounted && !mounted.may_be_more
}

#[cfg(test)]
mod tests;
