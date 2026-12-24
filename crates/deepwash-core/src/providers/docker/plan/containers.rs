use std::time::SystemTime;

use super::build::DockerOpts;
use super::draft::Draft;
use super::names::{UNKNOWN, write_date};
use super::reason::Reason;
use crate::model::{ContainerConsent, DockerKind, Risk, Size};
use crate::providers::docker::{ContainerInfo, ContainerState, Snapshot};
use crate::units::{format_size, has_reached_age};

const SECTION: &str = "Containers";
const VOLUMES: &str = "Uses the volumes";

pub fn draft_containers(snapshot: &Snapshot, options: &DockerOpts) -> Vec<Draft> {
    let engine_time = snapshot.engine_time;
    let containers = snapshot.containers.iter();
    containers
        .map(|container| draft_container(container, engine_time, options))
        .collect()
}

pub fn find_protection(state: ContainerState) -> Option<Reason> {
    match state {
        ContainerState::Running => Some(Reason::Running),
        ContainerState::Paused => Some(Reason::Paused),
        ContainerState::Restarting => Some(Reason::Restarting),
        ContainerState::Removing => Some(Reason::BeingRemoved),
        ContainerState::Created
        | ContainerState::Exited
        | ContainerState::Dead
        | ContainerState::Unknown => None,
    }
}

fn has_ended(state: ContainerState) -> bool {
    matches!(state, ContainerState::Exited | ContainerState::Dead)
}

fn draft_container(
    container: &ContainerInfo,
    engine_time: Option<SystemTime>,
    options: &DockerOpts,
) -> Draft {
    let name = container.name.clone();
    let mut draft = Draft::new(DockerKind::Container, &container.id, SECTION, name);
    draft.details = list_details(container);
    draft.size = container.writable_bytes;
    draft.last_used = container.finished_at.filter(|_| has_ended(container.state));
    draft.protection = find_protection(container.state);
    draft.consent = Some(describe_consent(container, options.all));
    draft.doubts = match container.state {
        ContainerState::Created => vec![Reason::NeverStarted],
        ContainerState::Dead => vec![Reason::HalfRemoved],
        ContainerState::Unknown => vec![Reason::StateUnknown],
        ContainerState::Exited => {
            list_doubts_from_exit(container, engine_time, options.stopped_days)
        }
        ContainerState::Running
        | ContainerState::Paused
        | ContainerState::Restarting
        | ContainerState::Removing => Vec::new(),
    };
    if draft.may_be_ticked() {
        draft.risk = Risk::Costly;
    }
    draft
}

fn describe_consent(container: &ContainerInfo, takes_everything: bool) -> ContainerConsent {
    match container.state {
        ContainerState::Running | ContainerState::Paused | ContainerState::Restarting
            if takes_everything =>
        {
            ContainerConsent::EvenRunning
        }
        state => ContainerConsent::OnlyStopped(
            state.describe_last_run(container.started_at, container.finished_at),
        ),
    }
}

fn list_doubts_from_exit(
    container: &ContainerInfo,
    engine_time: Option<SystemTime>,
    stopped_days: u32,
) -> Vec<Reason> {
    let from_date = match (container.finished_at, engine_time) {
        (None, _) => Some(Reason::ExitDateUnknown),
        (Some(_), None) => Some(Reason::EngineTimeUnknown),
        (Some(date), Some(now)) if date > now => Some(Reason::ExitDateInTheFuture),
        (Some(date), Some(now)) if !has_reached_age(date, now, stopped_days) => {
            Some(Reason::StoppedRecently(stopped_days))
        }
        (Some(_), Some(_)) => None,
    };
    let is_size_unknown = container.writable_bytes == Size::Unknown;
    let from_size = is_size_unknown.then_some(Reason::OwnFilesUnknown);
    from_date.into_iter().chain(from_size).collect()
}

fn list_details(container: &ContainerInfo) -> Vec<(&'static str, String)> {
    let image = container.image.clone();
    let mut details = vec![
        ("Name", container.name.clone()),
        ("State", name_state(container.state).into()),
        ("Image", image.unwrap_or(UNKNOWN.into())),
    ];
    if has_ended(container.state) {
        details.push(("Stopped", write_date(container.finished_at)));
    }
    details.push(("Own files", format_size(container.writable_bytes)));
    if let Some(project) = &container.compose_project {
        details.push(("Compose project", project.clone()));
    }
    let volumes = &container.volumes;
    let names = volumes.known.join(", ");
    match (names.is_empty(), volumes.may_be_more) {
        (true, true) => details.push((VOLUMES, UNKNOWN.into())),
        (true, false) => {}
        (false, true) => details.push((VOLUMES, format!("{names}, maybe others"))),
        (false, false) => details.push((VOLUMES, names)),
    }
    details
}

pub fn name_state(state: ContainerState) -> &'static str {
    match state {
        ContainerState::Created => "never started",
        ContainerState::Running => "running",
        ContainerState::Paused => "paused",
        ContainerState::Restarting => "restarting",
        ContainerState::Removing => "being removed",
        ContainerState::Exited => "stopped",
        ContainerState::Dead => "partly removed",
        ContainerState::Unknown => UNKNOWN,
    }
}
