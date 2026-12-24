use super::facts::{ContainerInfo, ContainerState};
use super::in_use::identifies_its_images;
use crate::model::Size;
use crate::providers::docker::EngineKind;

pub fn describe_unknowns(containers: &[ContainerInfo], kind: EngineKind) -> Vec<String> {
    let count = |is_concerned: &dyn Fn(&&ContainerInfo) -> bool| {
        containers.iter().filter(is_concerned).count()
    };
    let findings = [
        (
            count(&|container| misses_its_size_or_exit_date(container)),
            "do not give their size or exit date",
        ),
        (
            count(&|container| container.volumes.is_none()),
            "do not say which volumes they use, so no volume is known to be unused",
        ),
        (
            count(&|container| container.networks.is_none()),
            "do not say which networks they use, so no network is known to be unused",
        ),
        (
            count(&|container| !identifies_its_images(container, kind)),
            "do not say exactly which images they use, so no image is known to be unused",
        ),
    ];
    let describe = |(number, finding)| format!("Containers that {finding}: {number}");
    let found = findings.into_iter().filter(|(number, _)| *number > 0);
    found.map(describe).collect()
}

fn misses_its_size_or_exit_date(container: &ContainerInfo) -> bool {
    let has_ended = matches!(
        container.state,
        ContainerState::Exited | ContainerState::Dead
    );
    container.writable_bytes == Size::Unknown || (has_ended && container.finished_at.is_none())
}
