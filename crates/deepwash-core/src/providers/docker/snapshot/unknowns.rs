use super::facts::{ContainerInfo, ContainerState};
use crate::model::Size;

const NO_SIZE_OR_DATE: &str = "do not give their size or exit date";

pub fn describe_missing_facts(containers: &[ContainerInfo]) -> Option<String> {
    let misses_one = |container: &&ContainerInfo| misses_its_size_or_exit_date(container);
    describe(
        containers.iter().filter(misses_one).count(),
        NO_SIZE_OR_DATE,
    )
}

pub fn describe_unclear_uses(unclear_containers: usize, kind: &str) -> Option<String> {
    let finding = format!(
        "do not say clearly which {kind} they use, so no other of the {kind} is known to be unused"
    );
    describe(unclear_containers, &finding)
}

fn describe(containers: usize, finding: &str) -> Option<String> {
    (containers > 0).then(|| format!("Containers that {finding}: {containers}"))
}

fn misses_its_size_or_exit_date(container: &ContainerInfo) -> bool {
    let has_ended = matches!(
        container.state,
        ContainerState::Exited | ContainerState::Dead
    );
    container.writable_bytes == Size::Unknown || (has_ended && container.finished_at.is_none())
}
