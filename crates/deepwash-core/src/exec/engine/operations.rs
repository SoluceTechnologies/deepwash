use std::collections::HashMap;
use std::time::SystemTime;

use super::EngineError;
use crate::model::{CacheAge, CancelToken, DockerKind, InUse, Size};
use crate::safety::{Cleared, LiveState};

pub type CurrentUses = HashMap<(DockerKind, String), InUse>;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FoundImage {
    pub id: String,
    pub tags: Vec<String>,
    pub digests: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FoundVolume {
    pub created: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ImageRemoval {
    OnlyTheName,
    WholeImage,
}

pub trait EngineOps {
    fn address(&self) -> &str;
    fn read_identity(&self) -> Result<Option<String>, EngineError>;
    fn read_time(&self) -> Result<Option<SystemTime>, EngineError>;
    fn container_state(&self, id: &str) -> Result<LiveState, EngineError>;
    fn read_uses(&self, cancel: &CancelToken) -> Result<CurrentUses, EngineError>;
    fn find_image(&self, name_or_id: &str) -> Result<Option<FoundImage>, EngineError>;
    fn find_volume(&self, name: &str) -> Result<Option<FoundVolume>, EngineError>;
    fn remove_container(&self, cleared: &Cleared) -> Result<(), EngineError>;
    fn remove_running_container(&self, cleared: &Cleared) -> Result<(), EngineError>;
    fn remove_image_ref(
        &self,
        cleared: &Cleared,
        reference: &str,
    ) -> Result<ImageRemoval, EngineError>;
    fn remove_volume(&self, cleared: &Cleared) -> Result<(), EngineError>;
    fn remove_network(&self, cleared: &Cleared) -> Result<(), EngineError>;
    fn prune_cache(&self, cleared: &Cleared, unused_for: CacheAge) -> Result<Size, EngineError>;
}
