use std::collections::{BTreeSet, HashMap};

use bollard::models::{ContainerInspectResponse, ContainerSummary, EndpointSettings, MountPoint};
use bollard::query_parameters::ListContainersOptions;

use super::dates::read_date;
use super::facts::{ContainerInfo, ContainerState, keep_filled, read_size};
use super::inspection::Inspection;
use crate::exec::EngineError;
use crate::model::{CancelToken, Size};
use crate::providers::docker::Engine;

const COMPOSE_PROJECT: &str = "com.docker.compose.project";

impl Engine {
    pub(super) fn list_containers(
        &self,
        notes: &mut Vec<String>,
        cancel: &CancelToken,
    ) -> Result<Vec<ContainerInfo>, EngineError> {
        let question = self.client.list_containers(Some(ListContainersOptions {
            all: true,
            ..ListContainersOptions::default()
        }));
        let listed = self.ask(self.limits.listing, cancel, question)?;
        let listed: Vec<ContainerInfo> = listed
            .into_iter()
            .map(describe_listed)
            .collect::<Result<_, _>>()?;
        let inspections = self.inspect_containers(&listed, cancel)?;
        let mut containers = Vec::with_capacity(listed.len());
        let mut incomplete = 0_usize;
        for (container, inspection) in listed.into_iter().zip(inspections) {
            match inspection {
                Inspection::Known(answer) => containers.push(complete(container, *answer)),
                Inspection::Gone => {}
                Inspection::Failed => {
                    incomplete += 1;
                    containers.push(container);
                }
            }
        }
        if incomplete > 0 {
            let plural = if incomplete == 1 { "" } else { "s" };
            notes.push(format!(
                "The size and the exit date of {incomplete} container{plural} are not available, because the engine did not describe them"
            ));
        }
        Ok(containers)
    }
}

fn describe_listed(container: ContainerSummary) -> Result<ContainerInfo, EngineError> {
    let id = keep_filled(container.id).ok_or_else(|| EngineError::UnexpectedAnswer {
        message: "a container has no identifier".into(),
    })?;
    let state = container.state.as_ref();
    let networks = container.network_settings.and_then(|found| found.networks);
    let mut labels = container.labels.unwrap_or_default();
    Ok(ContainerInfo {
        name: choose_name(container.names.unwrap_or_default(), &id),
        image: keep_filled(container.image),
        image_id: keep_filled(container.image_id),
        state: state.map_or(ContainerState::Unknown, |state| read_state(state.as_ref())),
        finished_at: None,
        writable_bytes: Size::Unknown,
        volumes: list_volume_names(container.mounts.unwrap_or_default()),
        networks: list_network_names(networks.unwrap_or_default()),
        compose_project: keep_filled(labels.remove(COMPOSE_PROJECT)),
        id,
    })
}

fn complete(listed: ContainerInfo, answer: ContainerInspectResponse) -> ContainerInfo {
    let found = answer.state.unwrap_or_default();
    let state = found.status.as_ref();
    let state = state.map_or(ContainerState::Unknown, |state| read_state(state.as_ref()));
    let has_ended = matches!(state, ContainerState::Exited | ContainerState::Dead);
    let ended = found.finished_at.filter(|_| has_ended);
    let networks = answer.network_settings.and_then(|found| found.networks);
    let name = keep_filled(answer.name).map(|name| remove_slash(&name));
    ContainerInfo {
        name: name.unwrap_or(listed.name),
        image_id: keep_filled(answer.image).or(listed.image_id),
        state,
        finished_at: ended.as_deref().and_then(read_date),
        writable_bytes: read_size(answer.size_rw),
        volumes: answer.mounts.map_or(listed.volumes, list_volume_names),
        networks: networks.map_or(listed.networks, list_network_names),
        ..listed
    }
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

fn list_volume_names(mounts: Vec<MountPoint>) -> Vec<String> {
    let names = mounts
        .into_iter()
        .filter_map(|mount| keep_filled(mount.name));
    names.collect::<BTreeSet<_>>().into_iter().collect()
}

fn list_network_names(networks: HashMap<String, EndpointSettings>) -> Vec<String> {
    let mut names = BTreeSet::new();
    for (name, network) in networks {
        names.extend([keep_filled(Some(name)), keep_filled(network.network_id)]);
    }
    names.into_iter().flatten().collect()
}
