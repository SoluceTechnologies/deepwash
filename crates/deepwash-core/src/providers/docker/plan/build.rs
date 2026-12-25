use super::cache::draft_cache;
use super::containers::draft_containers;
use super::images::draft_images;
use super::networks::draft_networks;
use super::volumes::draft_volumes;
use crate::model::Plan;
use crate::providers::docker::{Snapshot, podman};

const NO_CACHE: &str = "Build cache: not available on this engine";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DockerOpts {
    pub stopped_days: u32,
    pub cache_days: u32,
    pub all: bool,
}

pub fn build(snapshot: &Snapshot, options: &DockerOpts) -> Plan {
    let engine = &snapshot.endpoint;
    let has_cache = podman::has_build_cache(engine.kind);
    let cache = snapshot.cache.as_ref().filter(|_| has_cache);
    let records = cache.map_or(&[][..], Vec::as_slice);
    let mut drafts = draft_containers(snapshot, options);
    drafts.extend(draft_images(snapshot));
    drafts.extend(draft_networks(snapshot));
    drafts.extend(draft_volumes(snapshot));
    let engine_time = snapshot.engine_time;
    drafts.extend(draft_cache(records, engine_time, options));
    let mut notes = snapshot.notes.clone();
    if !has_cache {
        notes.push(NO_CACHE.into());
    }
    Plan {
        items: drafts
            .into_iter()
            .map(|draft| draft.finish(snapshot, options.all))
            .collect(),
        notes,
        is_incomplete: snapshot.is_incomplete,
        ..Plan::default()
    }
}
