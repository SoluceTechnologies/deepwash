use std::time::Duration;

use super::EngineError;
use crate::safety::LiveState;

pub trait EngineOps {
    fn container_state(&self, id: &str) -> Result<LiveState, EngineError>;
    fn remove_container(&self, id: &str, force: bool) -> Result<(), EngineError>;
    fn remove_image_ref(&self, reference: &str) -> Result<(), EngineError>;
    fn remove_volume(&self, name: &str) -> Result<(), EngineError>;
    fn remove_network(&self, id: &str) -> Result<(), EngineError>;
    fn prune_cache(&self, unused_for: Duration) -> Result<u64, EngineError>;
    fn remove_build_records(&self) -> Result<(), EngineError>;
}
