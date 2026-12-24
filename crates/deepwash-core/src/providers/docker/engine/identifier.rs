use std::collections::HashSet;

use bollard::models::SystemInfo;

use super::Engine;
use crate::providers::docker::{EngineKind, podman};

pub fn keep_distinct_engines(engines: Vec<Engine>) -> Vec<Engine> {
    let mut known = HashSet::new();
    let is_new = |engine: &Engine| match &engine.identity {
        Some(identity) if podman::has_lasting_identifier(engine.endpoint.kind) => {
            known.insert(identity.clone())
        }
        _ => true,
    };
    let mut engines = engines;
    engines.retain(is_new);
    engines
}

pub fn read_identity(kind: EngineKind, info: &SystemInfo) -> Option<String> {
    let keep_filled = |text: &Option<String>| text.clone().filter(|text| !text.is_empty());
    if podman::has_lasting_identifier(kind) {
        return keep_filled(&info.id);
    }
    let computer = keep_filled(&info.name)?;
    let storage = keep_filled(&info.docker_root_dir)?;
    Some(format!("{storage} on {computer}"))
}
