use crate::applications::local_paths::NotLocal;
use crate::applications::machine::Machine;

const MARKS: [&str; 4] = [
    "run/.containerenv",
    ".dockerenv",
    "run/systemd/container",
    "run/host/container-manager",
];
const VARIABLE: &str = "container";

pub(super) const WHY_NOTHING_IS_TOLD: &str =
    "Deepwash runs in a container, which may see the home of a computer but not its applications";

pub(super) fn surrounds(machine: &Machine) -> bool {
    let is_here = |mark: &str| {
        let found = machine.local.resolve(&machine.root.join(mark));
        !matches!(found, Err(NotLocal::Missing))
    };
    (machine.find_variable)(VARIABLE).is_some() || MARKS.into_iter().any(is_here)
}
