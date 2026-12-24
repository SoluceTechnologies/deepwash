use super::facts::Snapshot;
use crate::exec::EngineError;
use crate::model::{CancelToken, Size};
use crate::providers::docker::Engine;

impl Engine {
    pub fn snapshot(&self, cancel: &CancelToken) -> Result<Snapshot, EngineError> {
        let mut notes = Vec::new();
        let images = self.list_images(cancel)?;
        let mut volumes = self.list_volumes(&mut notes, cancel)?;
        let networks = self.list_networks(cancel)?;
        let usage = self.measure_disk_usage(&mut notes, cancel)?;
        let sizes = usage.volume_sizes.unwrap_or_default();
        for volume in &mut volumes {
            volume.size = sizes.get(&volume.name).copied().unwrap_or(Size::Unknown);
        }
        let containers = self.list_containers(&mut notes, cancel)?;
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
