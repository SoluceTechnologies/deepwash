use std::collections::HashMap;
use std::time::SystemTime;

use bollard::models::{ContainerInspectResponse, ContainerSummary, EndpointSettings};

use super::dates::read_date;
use super::facts::{ContainerInfo, ContainerState, UsedNames, keep_filled, read_size};
use super::mounts::{read_asked_mounts, read_binds, read_mounts};
use super::uses::ContainerUses;
use crate::exec::EngineError;
use crate::model::Size;
use crate::providers::docker::{EngineKind, podman};

const COMPOSE_PROJECT: &str = "com.docker.compose.project";
const NO_IMAGE: &str = "sha256:";

pub struct Described {
    pub info: ContainerInfo,
    pub uses: ContainerUses,
}

pub fn describe_listed(
    container: ContainerSummary,
    kind: EngineKind,
) -> Result<Described, EngineError> {
    let id = keep_filled(container.id).ok_or_else(|| EngineError::UnexpectedAnswer {
        message: "a container has no identifier".into(),
    })?;
    let state = container.state.as_ref();
    let networks = container.network_settings.and_then(|found| found.networks);
    let network_mode = container.host_config.and_then(|asked| asked.network_mode);
    let mut labels = container.labels.unwrap_or_default();
    let info = ContainerInfo {
        name: choose_name(container.names.unwrap_or_default(), &id),
        image: keep_filled(container.image),
        image_id: keep_image_identifier(container.image_id),
        state: state.map_or(ContainerState::Unknown, |state| read_state(state.as_ref())),
        started_at: None,
        finished_at: None,
        writable_bytes: Size::Unknown,
        volumes: UsedNames::nothing_known(),
        mounted_images: UsedNames::nothing_known(),
        networks: UsedNames::nothing_known(),
        compose_project: keep_filled(labels.remove(COMPOSE_PROJECT)),
        id,
    };
    let mut uses = ContainerUses::default();
    if podman::runs_without_image(kind, &info) {
        uses.own_image.answer();
    }
    read_own_image(&mut uses, info.image_id.clone());
    read_mounts(&mut uses, container.mounts, kind);
    read_networks(&mut uses, networks, network_mode);
    Ok(Described { info, uses })
}

impl Described {
    pub fn complete(&mut self, answer: ContainerInspectResponse, kind: EngineKind) {
        let info = &mut self.info;
        let found = answer.state.unwrap_or_default();
        let state = found.status.as_ref();
        let state = state.map_or(ContainerState::Unknown, |state| read_state(state.as_ref()));
        info.started_at = read_known_date(found.started_at);
        info.finished_at = read_known_date(found.finished_at);
        info.writable_bytes = read_size(answer.size_rw);
        if let Some(name) = keep_filled(answer.name) {
            info.name = remove_slash(&name);
        }
        let image_id = keep_image_identifier(answer.image);
        if image_id.is_some() {
            info.image_id.clone_from(&image_id);
        }
        let networks = answer.network_settings.and_then(|found| found.networks);
        let asked = answer.host_config.unwrap_or_default();
        self.add_state(state);
        read_own_image(&mut self.uses, image_id);
        read_mounts(&mut self.uses, answer.mounts, kind);
        read_asked_mounts(&mut self.uses, asked.mounts);
        read_binds(&mut self.uses, asked.binds);
        read_networks(&mut self.uses, networks, asked.network_mode);
    }

    pub fn unite(&mut self, again: Self) {
        self.uses.unite(again.uses);
        self.add_state(again.info.state);
    }

    fn add_state(&mut self, state: ContainerState) {
        let info = &mut self.info;
        info.state = info.state.choose_the_one_that_protects(state);
        if !info.state.has_ended() {
            (info.started_at, info.finished_at) = (None, None);
        }
    }
}

pub fn read_known_date(written: Option<String>) -> Option<SystemTime> {
    read_date(&written?).ok().flatten()
}

fn read_own_image(uses: &mut ContainerUses, id: Option<String>) {
    if id.is_some() {
        uses.own_image.answer();
        uses.own_image.add([id]);
    }
}

fn read_networks(
    uses: &mut ContainerUses,
    networks: Option<HashMap<String, EndpointSettings>>,
    mode: Option<String>,
) {
    if networks.is_some() {
        uses.networks.answer();
    }
    for (name, network) in networks.unwrap_or_default() {
        uses.networks.add([Some(name), network.network_id]);
    }
    if mode.as_ref().is_some_and(|mode| !mode.is_empty()) {
        uses.networks.add([mode]);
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

pub fn read_state(written: &str) -> ContainerState {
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
