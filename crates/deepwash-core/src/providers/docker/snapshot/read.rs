use super::disk_usage::VolumeUses;
use super::facts::{ImageInfo, InUse, Snapshot, VolumeInfo};
use super::in_use::{mark_images_in_use, mark_networks_in_use, mark_volumes_in_use};
use super::unknowns::describe_unknowns;
use crate::exec::EngineError;
use crate::model::CancelToken;
use crate::providers::docker::{Engine, podman};

impl Engine {
    pub fn snapshot(&self, cancel: &CancelToken) -> Result<Snapshot, EngineError> {
        let mut notes = Vec::new();
        let kind = self.endpoint.kind;
        let mut images = self.list_images(cancel)?;
        let mut volumes = self.list_volumes(&mut notes, cancel)?;
        let mut networks = self.list_networks(cancel)?;
        let usage = self.measure_disk_usage(&mut notes, cancel)?;
        add_volume_uses(&mut volumes, &usage.volumes.unwrap_or_default());
        let containers = self.list_containers(cancel)?;
        mark_images_in_use(&mut images, &containers, kind);
        mark_volumes_in_use(&mut volumes, &containers);
        mark_networks_in_use(&mut networks, &containers);
        notes.extend(describe_unknowns(&containers, kind));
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
            notes,
        })
    }
}

fn add_volume_uses(volumes: &mut [VolumeInfo], uses: &VolumeUses) {
    for volume in volumes {
        let Some(found) = uses.get(&volume.name) else {
            continue;
        };
        volume.size = found.size;
        if found.is_referenced {
            volume.in_use = InUse::Yes;
        }
    }
}
