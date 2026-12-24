use std::collections::BTreeSet;

use super::describe_container::Described;
use super::facts::{ImageInfo, MountedImage, NetworkInfo, VolumeInfo};
use super::listed::Listed;
use super::look_up::Sightings;
use super::names::has_image_identifier;
use super::uses::Uses;

pub fn name_images(containers: &mut [Described], images: &[Listed<ImageInfo>], own: &Sightings) {
    for (index, container) in containers.iter_mut().enumerate() {
        if let Some(image) = own.list_objects(index).next() {
            container.info.image_id = Some(images[image].object.id.clone());
        }
        let mounted = list_names(&container.uses.mounted_images);
        let identify = |name: &String| {
            let mut images = images.iter().map(|image| &image.object);
            let image = images.find(|image| has_image_identifier(image, name));
            image.map(|image| image.id.clone())
        };
        container.info.mounted_images = mounted.map(|names| {
            let names = names.into_iter();
            let describe = |name| MountedImage {
                id: identify(&name),
                name,
            };
            names.map(describe).collect()
        });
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
        let named = list_names(&container.uses.volumes);
        let named = named.filter(|_| container.uses.folders.are_all_known());
        container.info.volumes = named.map(|mut names| {
            names.extend(by_folder);
            names.into_iter().collect()
        });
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
        container.info.networks = list_names(&container.uses.networks).map(|mut names| {
            names.retain(|name| !is_mode(name));
            names.extend(found);
            names.into_iter().collect()
        });
    }
}

fn list_names(uses: &Uses) -> Option<BTreeSet<String>> {
    let names = uses.list_known().flatten().cloned();
    uses.are_all_known().then(|| names.collect())
}
