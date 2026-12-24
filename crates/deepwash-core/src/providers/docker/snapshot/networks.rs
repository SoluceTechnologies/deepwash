use bollard::models::Network;
use bollard::query_parameters::ListNetworksOptions;

use super::facts::{InUse, NetworkInfo, keep_filled};
use super::listed::Listed;
use super::names::NetworkNames;
use crate::exec::EngineError;
use crate::model::CancelToken;
use crate::providers::docker::{Engine, EngineKind, podman};

const SCOPE_OF_A_CLUSTER: &str = "swarm";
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
    ) -> Result<Vec<Listed<NetworkInfo>>, EngineError> {
        let question = self.client.list_networks(None::<ListNetworksOptions>);
        let networks = self.ask(self.limits.listing, cancel, question)?;
        let sources = networks
            .iter()
            .filter_map(|network| network.config_from.as_ref());
        let sources: Vec<String> = sources
            .filter_map(|source| keep_filled(source.network.clone()))
            .collect();
        let describe = |network| describe_network(network, self.endpoint.kind);
        let networks: Result<Vec<_>, EngineError> = networks.into_iter().map(describe).collect();
        let mut networks = networks?;
        for source in find_sources(&networks, &sources) {
            networks[source].other_users = InUse::Yes;
        }
        Ok(networks)
    }
}

fn find_sources(networks: &[Listed<NetworkInfo>], written: &[String]) -> Vec<usize> {
    let names = NetworkNames::read(networks);
    let sources = written.iter().flat_map(|written| names.find(written));
    sources.collect()
}

fn describe_network(
    network: Network,
    kind: EngineKind,
) -> Result<Listed<NetworkInfo>, EngineError> {
    let (Some(id), Some(name)) = (keep_filled(network.id), keep_filled(network.name)) else {
        return Err(EngineError::UnexpectedAnswer {
            message: "a network has no identifier or no name".into(),
        });
    };
    let builtin = MADE_BY_THE_ENGINE.contains(&name.as_str())
        || network.ingress == Some(true)
        || podman::is_default_network(kind, &name);
    let object = NetworkInfo {
        id,
        name,
        builtin,
        in_use: InUse::Unknown,
        used_elsewhere: InUse::Unknown,
    };
    let may_have_other_users =
        network.scope.as_deref() == Some(SCOPE_OF_A_CLUSTER) || network.config_only == Some(true);
    let other_users = if may_have_other_users {
        InUse::Unknown
    } else {
        InUse::No
    };
    Ok(Listed {
        object,
        counted_containers: 0,
        other_users,
    })
}
