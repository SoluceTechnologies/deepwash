use super::disk_usage::{DiskUsage, VolumeUses};
use super::facts::{
    CacheInfo, ContainerInfo, ImageInfo, InUse, NetworkInfo, Snapshot, UnclearOfEachKind,
    VolumeInfo,
};
use super::in_use::{names_an_unlisted_image, settle_images, settle_networks, settle_volumes};
use super::inspection::Depth;
use super::listed::Listed;
use super::notes::Notes;
use super::settle::Settled;
use super::unknowns::{describe_missing_facts, describe_unclear_uses};
use crate::exec::EngineError;
use crate::model::CancelToken;
use crate::providers::docker::{Engine, podman};

pub struct SettledObjects {
    pub images: Settled<ImageInfo>,
    pub volumes: Settled<VolumeInfo>,
    pub networks: Settled<NetworkInfo>,
    containers: Vec<ContainerInfo>,
    cache: Option<Vec<CacheInfo>>,
}

impl Engine {
    pub fn snapshot(&self, cancel: &CancelToken) -> Result<Snapshot, EngineError> {
        let mut notes = Notes::default();
        let found = self.read_objects(Depth::Everything, &mut notes, cancel)?;
        let engine_time = self.note_engine_time(&mut notes, cancel)?;
        notes
            .texts
            .extend(describe_missing_facts(&found.containers));
        let unclear_containers = UnclearOfEachKind {
            images: found.images.unclear,
            volumes: found.volumes.unclear,
            networks: found.networks.unclear,
        };
        for (unclear, kind) in [
            (unclear_containers.volumes, "volumes"),
            (unclear_containers.networks, "networks"),
            (unclear_containers.images, "images"),
        ] {
            notes.texts.extend(describe_unclear_uses(unclear, kind));
        }
        let images = found.images.objects;
        let is_uncertain =
            |image: &ImageInfo| image.tags.is_empty() && image.in_use == InUse::Unknown;
        if self.hides_manifest_lists && images.iter().any(is_uncertain) {
            notes.tell(podman::HIDDEN_MANIFEST_LISTS);
        }
        Ok(Snapshot {
            endpoint: self.endpoint.clone(),
            engine_identity: self.identity.clone(),
            objection: self.find_objection(),
            engine_time,
            containers: found.containers,
            images,
            volumes: found.volumes.objects,
            networks: found.networks.objects,
            cache: found.cache,
            unclear_containers,
            notes: notes.texts,
            is_incomplete: notes.is_incomplete,
        })
    }

    pub(super) fn read_objects(
        &self,
        depth: Depth,
        notes: &mut Notes,
        cancel: &CancelToken,
    ) -> Result<SettledObjects, EngineError> {
        let images = self.list_images(cancel)?;
        let mut volumes = self.list_volumes(notes, cancel)?;
        let networks = self.list_networks(cancel)?;
        let usage = match depth {
            Depth::Everything => self.measure_disk_usage(notes, cancel)?,
            Depth::UsesOnly => DiskUsage::default(),
        };
        add_measures(&mut volumes, &usage.volumes.unwrap_or_default());
        let mut containers = self.list_containers(depth, cancel)?;
        let even_hidden_images = if names_an_unlisted_image(&images, &containers) {
            self.list_every_image(notes, cancel)?
        } else {
            Vec::new()
        };
        Ok(SettledObjects {
            images: settle_images(images, &even_hidden_images, &mut containers, cancel)?,
            volumes: settle_volumes(volumes, &mut containers, cancel)?,
            networks: settle_networks(networks, &mut containers, self.endpoint.kind, cancel)?,
            containers: containers
                .into_iter()
                .map(|container| container.info)
                .collect(),
            cache: usage.cache,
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
