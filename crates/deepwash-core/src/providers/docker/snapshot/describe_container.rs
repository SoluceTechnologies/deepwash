use std::collections::{BTreeSet, HashMap};

use bollard::models::{ContainerInspectResponse, ContainerSummary, EndpointSettings};

use super::dates::read_date;
use super::facts::{ContainerInfo, ContainerState, keep_filled, read_size};
use super::mounts::read_mounts;
use crate::exec::EngineError;
use crate::model::Size;
use crate::providers::docker::EngineKind;

const COMPOSE_PROJECT: &str = "com.docker.compose.project";
const NO_IMAGE: &str = "sha256:";
const USUAL_NETWORK_MODE: &str = "default";

pub fn describe_listed(
    container: ContainerSummary,
    kind: EngineKind,
) -> Result<ContainerInfo, EngineError> {
    let id = keep_filled(container.id).ok_or_else(|| EngineError::UnexpectedAnswer {
        message: "a container has no identifier".into(),
    })?;
    let state = container.state.as_ref();
    let networks = container.network_settings.and_then(|found| found.networks);
    let network_mode = container.host_config.and_then(|asked| asked.network_mode);
    let mounts = read_mounts(container.mounts, None, kind);
    let mut labels = container.labels.unwrap_or_default();
    Ok(ContainerInfo {
        name: choose_name(container.names.unwrap_or_default(), &id),
        image: keep_filled(container.image),
        image_id: keep_image_identifier(container.image_id),
        state: state.map_or(ContainerState::Unknown, |state| read_state(state.as_ref())),
        finished_at: None,
        writable_bytes: Size::Unknown,
        volumes: mounts.volumes,
        mounted_images: mounts.images,
        networks: networks.map(|networks| list_network_names(networks, network_mode)),
        compose_project: keep_filled(labels.remove(COMPOSE_PROJECT)),
        id,
    })
}

pub fn complete(
    listed: ContainerInfo,
    answer: ContainerInspectResponse,
    kind: EngineKind,
) -> ContainerInfo {
    let found = answer.state.unwrap_or_default();
    let state = found.status.as_ref();
    let state = state.map_or(ContainerState::Unknown, |state| read_state(state.as_ref()));
    let has_ended = matches!(state, ContainerState::Exited | ContainerState::Dead);
    let ended = found.finished_at.filter(|_| has_ended);
    let networks = answer.network_settings.and_then(|found| found.networks);
    let name = keep_filled(answer.name).map(|name| remove_slash(&name));
    let asked = answer.host_config.unwrap_or_default();
    let mounts = read_mounts(answer.mounts, asked.mounts, kind);
    ContainerInfo {
        name: name.unwrap_or(listed.name),
        image_id: keep_image_identifier(answer.image).or(listed.image_id),
        state,
        finished_at: ended.and_then(|date| read_date(&date).ok().flatten()),
        writable_bytes: read_size(answer.size_rw),
        volumes: mounts.volumes.or(listed.volumes),
        mounted_images: mounts.images.or(listed.mounted_images),
        networks: networks
            .map(|networks| list_network_names(networks, asked.network_mode))
            .or(listed.networks),
        ..listed
    }
}

fn keep_image_identifier(id: Option<String>) -> Option<String> {
    keep_filled(id).filter(|id| id != NO_IMAGE)
}

fn choose_name(names: Vec<String>, id: &str) -> String {
    let names = names.iter().map(|name| remove_slash(name));
    let is_own_name = |name: &String| !name.is_empty() && !name.contains('/');
    names.into_iter().find(is_own_name).unwrap_or(id.into())
}

fn remove_slash(name: &str) -> String {
    name.strip_prefix('/').unwrap_or(name).into()
}

fn read_state(written: &str) -> ContainerState {
    match written {
        "created" => ContainerState::Created,
        "running" | "stopping" => ContainerState::Running,
        "paused" => ContainerState::Paused,
        "restarting" => ContainerState::Restarting,
        "removing" => ContainerState::Removing,
        "exited" | "stopped" => ContainerState::Exited,
        "dead" => ContainerState::Dead,
        _ => ContainerState::Unknown,
    }
}

fn list_network_names(
    networks: HashMap<String, EndpointSettings>,
    mode: Option<String>,
) -> Vec<String> {
    let names_a_network = |mode: &String| mode != USUAL_NETWORK_MODE && !mode.contains(':');
    let mut names = BTreeSet::from([keep_filled(mode).filter(names_a_network)]);
    for (name, network) in networks {
        names.extend([keep_filled(Some(name)), keep_filled(network.network_id)]);
    }
    names.into_iter().flatten().collect()
}
