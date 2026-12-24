use super::facts::ContainerInfo;
use crate::model::Size;

const NO_SIZE_OR_DATE: &str = "do not give their size or exit date";

pub fn describe_missing_facts(containers: &[ContainerInfo]) -> Option<String> {
    let misses_one = |container: &&ContainerInfo| misses_its_size_or_exit_date(container);
    describe(
        containers.iter().filter(misses_one).count(),
        NO_SIZE_OR_DATE,
    )
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UnclearContainers {
    pub saying_too_little: usize,
    pub naming_something_unlisted: usize,
}

impl UnclearContainers {
    pub fn are_none(self) -> bool {
        self.saying_too_little == 0 && self.naming_something_unlisted == 0
    }
}

pub fn describe_unclear_uses(unclear: UnclearContainers, kind: &str) -> Vec<String> {
    let result = format!("so no other of the {kind} is known to be unused");
    let too_little = format!("do not say clearly which {kind} they use, {result}");
    let unlisted = format!("name {kind} that the engine does not list, {result}");
    let notes = [
        describe(unclear.saying_too_little, &too_little),
        describe(unclear.naming_something_unlisted, &unlisted),
    ];
    notes.into_iter().flatten().collect()
}

fn describe(containers: usize, finding: &str) -> Option<String> {
    (containers > 0).then(|| format!("Containers that {finding}: {containers}"))
}

fn misses_its_size_or_exit_date(container: &ContainerInfo) -> bool {
    let has_ended = container.state.has_ended();
    container.writable_bytes == Size::Unknown || (has_ended && container.finished_at.is_none())
}
