use super::inspection::Depth;
use super::notes::Notes;
use crate::exec::{CurrentUses, EngineError};
use crate::model::{CancelToken, DockerKind};
use crate::providers::docker::Engine;

impl Engine {
    pub(crate) fn read_current_uses(
        &self,
        cancel: &CancelToken,
    ) -> Result<CurrentUses, EngineError> {
        let found = self.read_objects(Depth::UsesOnly, &mut Notes::default(), cancel)?;
        let images = found.images.objects.into_iter();
        let images = images.map(|image| ((DockerKind::Image, image.id), image.in_use));
        let networks = found.networks.objects.into_iter();
        let networks = networks.map(|network| ((DockerKind::Network, network.id), network.in_use));
        let volumes = found.volumes.objects.into_iter();
        let volumes = volumes.map(|volume| ((DockerKind::Volume, volume.name), volume.in_use));
        Ok(images.chain(networks).chain(volumes).collect())
    }
}
