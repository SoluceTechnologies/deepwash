mod appimage;
mod compulsory_parts;
mod container;
mod debian;
mod desktop_entries;
mod exec_line;
mod flatpak;
mod flatpak_deployment;
mod needed_files;
mod owner_of_a_file;
mod packages;
mod pacman;
mod rpm;
mod settings_marks;
mod snap;

pub(crate) use self::desktop_entries::find_key;
pub(crate) use self::exec_line::find_program;
pub(crate) use self::owner_of_a_file::find_package_of;
use self::packages::Survey;
pub(crate) use self::pacman::find_row;
use super::machine::Machine;
use super::sources::gather;
use super::{Installed, Source};
use crate::safety::System;

pub(super) fn list(machine: &Machine) -> Installed {
    let survey = machine
        .times
        .measure("what the system needs", || Survey::read(machine));
    let mut installed = gather(
        &[
            ("debian", &|| debian::list(machine, &survey)),
            ("rpm", &|| rpm::list(machine, &survey)),
            ("pacman", &|| pacman::list(machine, &survey)),
            ("snap", &|| snap::list(machine)),
            ("flatpak", &|| flatpak::list(machine)),
        ],
        machine.times,
    );
    let packages = installed.applications.iter().chain(&installed.others);
    if !packages.map(|found| found.source).any(is_native) {
        let why =
            "No package was found of a package manager that Deepwash knows: dpkg, rpm or pacman";
        installed.add_problem(None, why);
    }
    let images = || appimage::list(machine, &survey);
    installed.merge(machine.times.measure("appimage", images));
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
