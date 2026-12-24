use super::disk_usage::VolumeUses;
use super::facts::{ContainerInfo, ImageInfo, InUse, Snapshot, UnclearOfEachKind, VolumeInfo};
use super::in_use::{settle_images, settle_networks, settle_volumes};
use super::listed::Listed;
use super::unknowns::{describe_missing_facts, describe_unclear_uses};
use crate::exec::EngineError;
use crate::model::CancelToken;
use crate::providers::docker::{Engine, podman};

impl Engine {
    pub fn snapshot(&self, cancel: &CancelToken) -> Result<Snapshot, EngineError> {
        let mut notes = Vec::new();
        let images = self.list_images(cancel)?;
        let mut volumes = self.list_volumes(&mut notes, cancel)?;
        let networks = self.list_networks(cancel)?;
        let usage = self.measure_disk_usage(&mut notes, cancel)?;
        add_measures(&mut volumes, &usage.volumes.unwrap_or_default());
        let mut containers = self.list_containers(cancel)?;
        let even_hidden_images = self.list_every_image(&mut notes, cancel)?;
        let images = settle_images(images, &even_hidden_images, &mut containers, cancel)?;
        let volumes = settle_volumes(volumes, &mut containers, cancel)?;
        let networks = settle_networks(networks, &mut containers, self.endpoint.kind, cancel)?;
        let containers: Vec<ContainerInfo> = containers
            .into_iter()
            .map(|container| container.info)
            .collect();
        notes.extend(describe_missing_facts(&containers));
        let unclear_containers = UnclearOfEachKind {
            images: images.unclear,
            volumes: volumes.unclear,
            networks: networks.unclear,
        };
        for (unclear, kind) in [
            (unclear_containers.volumes, "volumes"),
            (unclear_containers.networks, "networks"),
            (unclear_containers.images, "images"),
        ] {
            notes.extend(describe_unclear_uses(unclear, kind));
        }
        let (images, volumes, networks) = (images.objects, volumes.objects, networks.objects);
        let is_uncertain =
            |image: &ImageInfo| image.tags.is_empty() && image.in_use == InUse::Unknown;
        if self.hides_manifest_lists && images.iter().any(is_uncertain) {
            notes.push(podman::HIDDEN_MANIFEST_LISTS.into());
        }
        Ok(Snapshot {
            endpoint: self.endpoint.clone(),
            containers,
            images,
            volumes,
            networks,
            cache: usage.cache,
            unclear_containers,
            notes,
        })
    }
}

fn add_measures(volumes: &mut [Listed<VolumeInfo>], uses: &VolumeUses) {
    for volume in volumes {
        if let Some(found) = uses.get(&volume.object.name) {
            volume.object.size = found.size;
            volume.counted_containers = found.counted_containers;
        }
    }
}
