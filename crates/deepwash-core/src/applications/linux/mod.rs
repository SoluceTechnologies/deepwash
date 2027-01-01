mod appimage;
mod debian;
mod desktop_entries;
mod exec_line;
mod flatpak;
mod needed_files;
mod packages;
mod pacman;
mod rpm;
mod rpm_marks;
mod snap;

use self::packages::Survey;
use super::Installed;
use super::machine::Machine;
use super::sources::gather;
use crate::safety::System;

pub(super) fn list(machine: &Machine) -> Installed {
    let survey = Survey::read(machine);
    let installed = gather(&[
        &|| debian::list(machine, &survey),
        &|| rpm::list(machine, &survey),
        &|| pacman::list(machine, &survey),
        &|| snap::list(machine),
        &|| flatpak::list(machine),
        &|| appimage::list(machine),
    ]);
    installed.finish(System::Linux, machine.own_program)
}

#[cfg(all(test, unix))]
mod tests;
