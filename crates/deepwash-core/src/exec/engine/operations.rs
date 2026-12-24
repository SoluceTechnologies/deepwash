use std::time::Duration;

use super::EngineError;
use crate::safety::LiveState;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FoundImage {
    pub id: String,
    pub tags: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FoundVolume {
    pub created: Option<String>,
}

pub trait EngineOps {
    fn address(&self) -> &str;
    fn container_state(&self, id: &str) -> Result<LiveState, EngineError>;
    fn find_image(&self, name_or_id: &str) -> Result<Option<FoundImage>, EngineError>;
    fn find_volume(&self, name: &str) -> Result<Option<FoundVolume>, EngineError>;
    fn remove_container(&self, id: &str, force: bool) -> Result<(), EngineError>;
    fn remove_image_ref(&self, reference: &str) -> Result<(), EngineError>;
    fn remove_volume(&self, name: &str) -> Result<(), EngineError>;
    fn remove_network(&self, id: &str) -> Result<(), EngineError>;
    fn prune_cache(&self, unused_for: Duration) -> Result<u64, EngineError>;
    fn remove_build_records(&self) -> Result<(), EngineError>;
}
