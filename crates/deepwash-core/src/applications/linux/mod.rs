mod appimage;
mod compulsory_parts;
mod container;
mod debian;
mod desktop_entries;
mod exec_line;
mod flatpak;
mod flatpak_deployment;
mod needed_files;
mod packages;
mod pacman;
mod rpm;
mod settings_marks;
mod snap;

pub(crate) use self::desktop_entries::find_key;
pub(crate) use self::exec_line::find_program;
use self::packages::Survey;
pub(crate) use self::pacman::find_row;
use super::machine::Machine;
use super::sources::gather;
use super::{Installed, Source};
use crate::safety::System;

pub(super) fn list(machine: &Machine) -> Installed {
    let survey = Survey::read(machine);
    let mut installed = gather(&[
        &|| debian::list(machine, &survey),
        &|| rpm::list(machine, &survey),
        &|| pacman::list(machine, &survey),
        &|| snap::list(machine),
        &|| flatpak::list(machine),
    ]);
    let packages = installed.applications.iter().chain(&installed.others);
    if !packages.map(|found| found.source).any(is_native) {
        let why =
            "No package was found of a package manager that Deepwash knows: dpkg, rpm or pacman";
        installed.add_problem(None, why);
    }
    installed.merge(appimage::list(machine, &survey));
    if container::surrounds(machine) {
        installed.tell_nothing(container::WHY_NOTHING_IS_TOLD);
    }
    installed.finish(System::Linux, machine.own_program)
}

fn is_native(source: Source) -> bool {
    matches!(
        source,
        Source::Apt | Source::Dnf | Source::Zypper | Source::Pacman
    )
}

#[cfg(all(test, unix))]
mod tests;
