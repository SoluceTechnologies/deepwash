mod appimage;
mod debian;
mod desktop_entries;
mod exec_line;
mod flatpak;
mod packages;
mod pacman;
mod rpm;
mod snap;

use super::Installed;
use super::machine::Machine;
use super::sources::gather;

pub(super) fn list(machine: &Machine) -> Installed {
    let entries = packages::list_entries(machine);
    gather(&[
        &|| debian::list(machine, &entries),
        &|| rpm::list(machine, &entries),
        &|| pacman::list(machine, &entries),
        &|| snap::list(machine),
        &|| flatpak::list(machine),
        &|| appimage::list(machine),
    ])
}

#[cfg(all(test, unix))]
mod tests;
