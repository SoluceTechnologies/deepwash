use std::collections::BTreeSet;

use super::describe_container::Described;
use super::facts::{ImageInfo, MountedImage, NetworkInfo, UsedNames, VolumeInfo};
use super::listed::Listed;
use super::look_up::Sightings;
use super::names::has_image_identifier;
use super::uses::Uses;

pub fn name_images(containers: &mut [Described], images: &[Listed<ImageInfo>], own: &Sightings) {
    for (index, container) in containers.iter_mut().enumerate() {
        if let Some(image) = own.list_objects(index).next() {
            container.info.image_id = Some(images[image].object.id.clone());
        }
        let identify = |name: &String| {
            let mut images = images.iter().map(|image| &image.object);
            let image = images.find(|image| has_image_identifier(image, name));
            image.map(|image| image.id.clone())
        };
        let mounted = &container.uses.mounted_images;
        let names = list_names(mounted).into_iter();
        let describe = |name| MountedImage {
            id: identify(&name),
            name,
        };
        container.info.mounted_images = UsedNames {
            known: names.map(describe).collect(),
            may_be_more: !mounted.are_all_known(),
        };
    }
}

pub fn name_volumes(
    containers: &mut [Described],
    volumes: &[Listed<VolumeInfo>],
    folders: &Sightings,
) {
    for (index, container) in containers.iter_mut().enumerate() {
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
