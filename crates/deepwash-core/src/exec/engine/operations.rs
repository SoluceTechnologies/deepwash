use std::collections::HashMap;

use super::EngineError;
use crate::model::{CacheAge, CancelToken, DockerKind, InUse, Size};
use crate::safety::{ForcePermit, LiveState};

pub type CurrentUses = HashMap<(DockerKind, String), InUse>;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FoundImage {
    pub id: String,
    pub tags: Vec<String>,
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
    fn container_state(&self, id: &str) -> Result<LiveState, EngineError>;
    fn read_uses(&self, cancel: &CancelToken) -> Result<CurrentUses, EngineError>;
    fn find_image(&self, name_or_id: &str) -> Result<Option<FoundImage>, EngineError>;
    fn find_volume(&self, name: &str) -> Result<Option<FoundVolume>, EngineError>;
    fn remove_container(&self, id: &str) -> Result<(), EngineError>;
    fn remove_running_container(&self, permit: &ForcePermit) -> Result<(), EngineError>;
    fn remove_image_ref(&self, reference: &str) -> Result<ImageRemoval, EngineError>;
    fn remove_volume(&self, name: &str) -> Result<(), EngineError>;
    fn remove_network(&self, id: &str) -> Result<(), EngineError>;
    fn prune_cache(&self, unused_for: CacheAge) -> Result<Size, EngineError>;
}
