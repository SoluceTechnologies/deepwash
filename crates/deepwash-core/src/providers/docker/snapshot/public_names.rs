use std::collections::BTreeSet;

use super::describe_container::Described;
use super::facts::{ImageInfo, MountedImage, NetworkInfo, UsedNames, VolumeInfo};
use super::listed::Listed;
use super::look_up::{Sightings, stop_if_cancelled};
use super::names::ImageNames;
use super::uses::Uses;
use crate::exec::EngineError;
use crate::model::CancelToken;

pub fn name_images(
    containers: &mut [Described],
    images: &[Listed<ImageInfo>],
    names: &ImageNames,
    own: &Sightings,
) {
    let read_identifier = |image: &usize| images[*image].object.id.clone();
    for (index, container) in containers.iter_mut().enumerate() {
        if let Some(image) = own.list_objects(index).next() {
            container.info.image_id = Some(read_identifier(&image));
        }
        let mounted = &container.uses.mounted_images;
        let describe = |name: String| MountedImage {
            id: names.find(&name).first().map(read_identifier),
            name,
        };
        container.info.mounted_images = UsedNames {
            known: list_names(mounted).into_iter().map(describe).collect(),
            may_be_more: !mounted.are_all_known(),
        };
    }
}

pub fn name_volumes(
    containers: &mut [Described],
    volumes: &[Listed<VolumeInfo>],
    folders: &Sightings,
    cancel: &CancelToken,
) -> Result<(), EngineError> {
    for (index, container) in containers.iter_mut().enumerate() {
        stop_if_cancelled(cancel)?;
        let by_folder = folders.list_objects(index);
        let by_folder = by_folder.map(|volume| volumes[volume].object.name.clone());
        let uses = &container.uses;
        let mut names = list_names(&uses.volumes);
        names.extend(by_folder);
        container.info.volumes = UsedNames {
            known: names.into_iter().collect(),
            may_be_more: !uses.volumes.are_all_known() || !uses.folders.are_all_known(),
        };
    }
    Ok(())
}

pub fn name_networks(
    containers: &mut [Described],
    networks: &[Listed<NetworkInfo>],
    named: &Sightings,
    is_mode: impl Fn(&str) -> bool,
) {
    for (index, container) in containers.iter_mut().enumerate() {
        let found = named.list_objects(index);
        let found = found.map(|network| networks[network].object.id.clone());
        let mut names = list_names(&container.uses.networks);
        names.retain(|name| !is_mode(name));
        names.extend(found);
        container.info.networks = UsedNames {
            known: names.into_iter().collect(),
            may_be_more: !container.uses.networks.are_all_known(),
        };
    }
}

fn list_names(uses: &Uses) -> BTreeSet<String> {
    uses.list_known().flatten().cloned().collect()
}
