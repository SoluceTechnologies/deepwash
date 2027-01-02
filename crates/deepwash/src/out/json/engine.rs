use deepwash_core::model::Item;
use deepwash_core::providers::docker::EngineKind;
use serde::Serialize;

use crate::run::{EngineSummary, find_kind, is_at};

#[derive(Debug, Serialize)]
pub struct EngineEntry {
    pub name: String,
    pub address: String,
    pub kind: &'static str,
    pub local: bool,
    pub problem: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct ObjectEntry {
    pub kind: &'static str,
    pub engine: Option<String>,
}

impl From<&EngineSummary> for EngineEntry {
    fn from(engine: &EngineSummary) -> Self {
        Self {
            name: engine.name.clone(),
            address: engine.address.clone(),
            kind: match engine.kind {
                EngineKind::Docker => "docker",
                EngineKind::Podman => "podman",
            },
            local: engine.is_local,
            problem: engine.problem.clone(),
        }
    }
}

impl ObjectEntry {
    pub fn describe(item: &Item, engines: &[EngineSummary]) -> Option<Self> {
        let engine = engines.iter().find(|engine| is_at(item, engine));
        find_kind(item).map(|kind| Self {
            kind: kind.name(),
            engine: engine.map(|engine| engine.name.clone()),
        })
    }
}
