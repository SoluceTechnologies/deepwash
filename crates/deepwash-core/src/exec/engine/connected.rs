#![allow(
    clippy::disallowed_methods,
    reason = "this is the only place that changes a container engine"
)]

use std::collections::HashMap;
use std::time::{Duration, SystemTime};

use bollard::models::BuildPruneResponse;
use bollard::query_parameters::{
    PruneBuildOptions, RemoveContainerOptions, RemoveImageOptions, RemoveVolumeOptions,
};

use super::clearance::{
    check_age_is_cleared, check_reference_is_cleared, find_cleared_object, find_container_to_force,
};
use super::names::check_name;
use super::{CurrentUses, EngineError, EngineOps, FoundImage, FoundVolume, ImageRemoval};
use crate::model::{CacheAge, CancelToken, DockerKind, Size};
use crate::providers::docker::{Change, Engine, has_build_cache};
use crate::safety::{Cleared, LiveState};

impl EngineOps for Engine {
    fn address(&self) -> &str {
        &self.endpoint().host
    }

    fn read_time(&self) -> Result<Option<SystemTime>, EngineError> {
        self.read_engine_time(&CancelToken::new())
    }

    fn container_state(&self, id: &str) -> Result<LiveState, EngineError> {
        check_name(id)?;
        self.read_container_state(id)
    }

    fn read_uses(&self, cancel: &CancelToken) -> Result<CurrentUses, EngineError> {
        self.read_current_uses(cancel)
    }

    fn find_image(&self, name_or_id: &str) -> Result<Option<FoundImage>, EngineError> {
        check_name(name_or_id)?;
        self.read_image(name_or_id)
    }

    fn find_volume(&self, name: &str) -> Result<Option<FoundVolume>, EngineError> {
        check_name(name)?;
        self.read_volume(name)
    }

    fn remove_container(&self, cleared: &Cleared) -> Result<(), EngineError> {
        let id = find_cleared_object(self.address(), cleared, DockerKind::Container)?;
        request_container_removal(self, id, false)
    }

    fn remove_running_container(&self, cleared: &Cleared) -> Result<(), EngineError> {
        let id = find_container_to_force(self.address(), cleared)?;
        request_container_removal(self, id, true)
    }

    fn remove_image_ref(
        &self,
        cleared: &Cleared,
        reference: &str,
    ) -> Result<ImageRemoval, EngineError> {
        find_cleared_object(self.address(), cleared, DockerKind::Image)?;
        check_reference_is_cleared(cleared, reference)?;
        check_name(reference)?;
        let options = RemoveImageOptions {
            force: false,
            noprune: true,
            platforms: None,
        };
        let removed = self.request_change(Change::OneObject, async |client| {
            client.remove_image(reference, Some(options), None).await
        })?;
        if removed.iter().any(|entry| entry.deleted.is_some()) {
            Ok(ImageRemoval::WholeImage)
        } else {
            Ok(ImageRemoval::OnlyTheName)
        }
    }

    fn remove_volume(&self, cleared: &Cleared) -> Result<(), EngineError> {
        let name = find_cleared_object(self.address(), cleared, DockerKind::Volume)?;
        check_name(name)?;
        let options = RemoveVolumeOptions { force: false };
        self.request_change(Change::OneObject, async |client| {
            client.remove_volume(name, Some(options)).await
        })
    }

    fn remove_network(&self, cleared: &Cleared) -> Result<(), EngineError> {
        let id = find_cleared_object(self.address(), cleared, DockerKind::Network)?;
        check_name(id)?;
        self.request_change(Change::OneObject, async |client| {
            client.remove_network(id).await
        })
    }

    fn prune_cache(&self, cleared: &Cleared, unused_for: CacheAge) -> Result<Size, EngineError> {
        find_cleared_object(self.address(), cleared, DockerKind::BuildCache)?;
        check_age_is_cleared(cleared, unused_for)?;
        if !has_build_cache(self.endpoint().kind) {
            return Err(EngineError::Unsupported {
                host: self.endpoint().host.clone(),
                reason: "it has no build cache of its own, so nothing was removed",
            });
        }
        let options = PruneBuildOptions {
            all: Some(true),
            filters: write_age(unused_for, self.longest_cache_removal()),
            ..PruneBuildOptions::default()
        };
        let answer = self.request_change(Change::BuildCache, async |client| {
            client.prune_build(Some(options)).await
        })?;
        Ok(read_freed_size(&answer))
    }
}

fn request_container_removal(engine: &Engine, id: &str, force: bool) -> Result<(), EngineError> {
    check_name(id)?;
    let options = RemoveContainerOptions {
        force,
        v: false,
        link: false,
    };
    engine.request_change(Change::OneObject, async |client| {
        client.remove_container(id, Some(options)).await
    })
}

fn write_age(unused_for: CacheAge, margin: Duration) -> Option<HashMap<String, Vec<String>>> {
    match unused_for {
        CacheAge::EveryAge => None,
        CacheAge::SecondsOrMore(seconds) => {
            let seconds = seconds.get().saturating_add(margin.as_secs());
            Some(HashMap::from([(
                "until".into(),
                vec![format!("{seconds}s")],
            )]))
        }
    }
}

fn read_freed_size(answer: &BuildPruneResponse) -> Size {
    let freed = answer.space_reclaimed;
    let freed = freed.and_then(|bytes| u64::try_from(bytes).ok());
    freed.map_or(Size::Unknown, Size::Estimated)
}
