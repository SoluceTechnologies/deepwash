use std::time::SystemTime;

use deepwash_core::providers::docker::{Endpoint, EngineKind};
use deepwash_core::sanitize::{clean_text, escape_text};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EngineSummary {
    pub name: String,
    pub address: String,
    pub kind: EngineKind,
    pub is_local: bool,
    pub problem: Option<String>,
    pub time: Option<SystemTime>,
}

impl From<&Endpoint> for EngineSummary {
    fn from(endpoint: &Endpoint) -> Self {
        Self {
            name: endpoint.name.clone(),
            address: endpoint.host.clone(),
            kind: endpoint.kind,
            is_local: endpoint.local,
            problem: None,
            time: None,
        }
    }
}

impl EngineSummary {
    pub fn describe(&self) -> String {
        let place = if self.is_local { "" } else { "REMOTE " };
        let kind = match self.kind {
            EngineKind::Docker => "Docker",
            EngineKind::Podman => "Podman",
        };
        let name = self.write_name();
        let address = clean_text(self.address.as_ref());
        format!("{place}{kind} engine '{name}' at {address}")
    }

    pub fn write_name(&self) -> String {
        escape_text(self.name.as_ref())
    }

    pub fn is_named(&self, typed: &str) -> bool {
        let typed = typed.trim();
        typed == self.name || typed == self.write_name()
    }
}
