use super::describe_container::Described;
use super::facts::{ImageInfo, NetworkInfo, VolumeInfo};
use super::folders::VolumeFolders;
use super::listed::Listed;
use super::look_up::{Clarity, look_up};
use super::names::{ImageNames, NetworkNames, is_whole_identifier, read_volume_names};
use super::public_names::{name_images, name_networks, name_volumes};
use super::settle::{Settled, settle};
use crate::exec::EngineError;
use crate::model::CancelToken;
use crate::providers::docker::{EngineKind, podman};

pub fn names_an_unlisted_image(images: &[Listed<ImageInfo>], containers: &[Described]) -> bool {
    let names = ImageNames::read(images.iter().map(|image| &image.object.id));
    let is_unlisted = |written: &String| names.find(written).is_empty();
    containers.iter().any(|container| {
        let own = container.uses.own_image.list_known();
        let mut named = own.chain(container.uses.mounted_images.list_known());
        named.any(|spellings| spellings.iter().all(is_unlisted))
    })
}

pub fn settle_images(
    images: Vec<Listed<ImageInfo>>,
    even_hidden_images: &[String],
    containers: &mut [Described],
    cancel: &CancelToken,
) -> Result<Settled<ImageInfo>, EngineError> {
    let names = ImageNames::read(images.iter().map(|image| &image.object.id));
    let find = |written: &str| names.find(written);
    let even_hidden = ImageNames::read(even_hidden_images.iter());
    let explain = |written: &str| {
        if !even_hidden.find(written).is_empty() {
            Clarity::Clear
        } else if is_whole_identifier(written) {
            Clarity::NamesSomethingUnlisted
        } else {
            Clarity::Unclear
        }
    };
    let own = containers.iter().map(|container| &container.uses.own_image);
    let own = look_up(own, images.len(), find, explain, cancel)?;
    let mounted = containers.iter();
    let mounted = mounted.map(|container| &container.uses.mounted_images);
    let mounted = look_up(mounted, images.len(), find, explain, cancel)?;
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
    let named = look_up(
        named,
        volumes.len(),
        find,
        |_| Clarity::NamesSomethingUnlisted,
        cancel,
    )?;
    let folders = VolumeFolders::read(&volumes);
    let find = |written: &str| folders.find_sharing(written);
    let mounted = containers.iter().map(|container| &container.uses.folders);
    let mounted = look_up(mounted, volumes.len(), find, |_| Clarity::Clear, cancel)?;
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
    let explain = |written: &str| {
        if is_mode(written) {
            Clarity::Clear
        } else {
            Clarity::NamesSomethingUnlisted
        }
    };
    let named = look_up(named, networks.len(), find, explain, cancel)?;
    name_networks(containers, &networks, &named, is_mode);
    Ok(settle(networks, &named, None))
}

#[cfg(test)]
mod tests;
