use std::collections::HashSet;

use bollard::Docker;

use super::Engine;

pub fn keep_distinct_engines(engines: Vec<Engine>) -> Vec<Engine> {
    let mut known = HashSet::new();
    let is_new = |engine: &Engine| match &engine.identifier {
        Some(identifier) => known.insert(identifier.clone()),
        None => true,
    };
    let mut engines = engines;
    engines.retain(is_new);
    engines
}

pub async fn read_identifier(client: &Docker) -> Option<String> {
    let identifier = client.info().await.ok()?.id?;
    (!identifier.is_empty()).then_some(identifier)
}
