use bollard::models::Network;
use bollard::query_parameters::ListNetworksOptions;

use super::facts::{NetworkInfo, keep_filled};
use crate::exec::EngineError;
use crate::model::CancelToken;
use crate::providers::docker::{Engine, EngineKind, podman};

const MADE_BY_THE_ENGINE: [&str; 6] = [
    "bridge",
    "host",
    "none",
    "nat",
    "Default Switch",
    "docker_gwbridge",
];

impl Engine {
    pub(super) fn list_networks(
        &self,
        cancel: &CancelToken,
    ) -> Result<Vec<NetworkInfo>, EngineError> {
        let question = self.client.list_networks(None::<ListNetworksOptions>);
        let networks = self.ask(self.limits.listing, cancel, question)?;
        let describe = |network| describe_network(network, self.endpoint.kind);
        networks.into_iter().map(describe).collect()
    }
}

fn describe_network(network: Network, kind: EngineKind) -> Result<NetworkInfo, EngineError> {
    let (Some(id), Some(name)) = (keep_filled(network.id), keep_filled(network.name)) else {
        return Err(EngineError::UnexpectedAnswer {
            message: "a network has no identifier or no name".into(),
        });
    };
    let builtin = MADE_BY_THE_ENGINE.contains(&name.as_str())
        || network.ingress == Some(true)
        || podman::is_default_network(kind, &name);
    Ok(NetworkInfo { id, name, builtin })
}
