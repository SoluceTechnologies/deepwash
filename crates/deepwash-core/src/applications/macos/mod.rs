mod bundles;
mod casks;
mod information;
mod last_use;

use super::Installed;
use super::machine::Machine;

pub(super) fn list(machine: &Machine) -> Installed {
    let mut installed = bundles::list(machine);
    casks::name_casks(machine, &mut installed);
    last_use::add_last_uses(machine, &mut installed.applications);
    installed
}

#[cfg(all(test, unix))]
mod tests;
