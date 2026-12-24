use std::collections::HashSet;

use super::facts::{ContainerInfo, ImageInfo, InUse, NetworkInfo, VolumeInfo};
use crate::providers::docker::{EngineKind, podman};

struct Uses<'a> {
    names: HashSet<&'a str>,
    are_complete: bool,
}

impl Uses<'_> {
    fn complete(&self, said_by_the_engine: InUse, names: &[&str]) -> InUse {
        if names.iter().any(|name| self.names.contains(name)) {
            return InUse::Yes;
        }
        match said_by_the_engine {
            InUse::No if !self.are_complete => InUse::Unknown,
            other => other,
        }
    }
}

pub fn mark_images_in_use(
    images: &mut [ImageInfo],
    containers: &[ContainerInfo],
    kind: EngineKind,
) {
    let uses = list_used_images(containers, kind);
    for image in images {
        image.in_use = uses.complete(image.in_use, &[&image.id]);
    }
}

pub fn mark_volumes_in_use(volumes: &mut [VolumeInfo], containers: &[ContainerInfo]) {
    let uses = list_used_names(containers, |container| container.volumes.as_deref());
    for volume in volumes {
        volume.in_use = uses.complete(volume.in_use, &[&volume.name]);
    }
}

pub fn mark_networks_in_use(networks: &mut [NetworkInfo], containers: &[ContainerInfo]) {
    let uses = list_used_names(containers, |container| container.networks.as_deref());
    for network in networks {
        network.in_use = uses.complete(network.in_use, &[&network.id, &network.name]);
    }
}

pub fn identifies_its_images(container: &ContainerInfo, kind: EngineKind) -> bool {
    let knows_its_own = container.image_id.is_some() || podman::runs_without_image(kind, container);
    let mounted = container.mounted_images.as_ref();
    let knows_the_mounted =
        mounted.is_some_and(|images| images.iter().all(|image| image.id.is_some()));
    knows_its_own && knows_the_mounted
}

fn list_used_images(containers: &[ContainerInfo], kind: EngineKind) -> Uses<'_> {
    let mut names = HashSet::new();
    let mut are_complete = true;
    for container in containers {
        are_complete &= identifies_its_images(container, kind);
        let mounted = container.mounted_images.iter().flatten();
        names.extend(mounted.filter_map(|image| image.id.as_deref()));
        names.extend(container.image_id.as_deref());
    }
    Uses {
        names,
        are_complete,
    }
}

fn list_used_names(
    containers: &[ContainerInfo],
    read: impl Fn(&ContainerInfo) -> Option<&[String]>,
) -> Uses<'_> {
    let lists: Vec<Option<&[String]>> = containers.iter().map(read).collect();
    Uses {
        are_complete: lists.iter().all(Option::is_some),
        names: lists
            .into_iter()
            .flatten()
            .flatten()
            .map(String::as_str)
            .collect(),
    }
}
