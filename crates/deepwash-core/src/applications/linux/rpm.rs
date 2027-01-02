use std::path::PathBuf;

use super::packages::{Owner, Package, PackageManager, Survey, sort_packages};
use super::settings_marks::read_marks;
use crate::applications::fields::{Entries, clean_field, split_columns};
use crate::applications::machine::Machine;
use crate::applications::names::is_rpm_package;
use crate::applications::{Installed, Marking, Source, leave_out_architecture};
use crate::exec::{RPM_OWNERS, RPM_PACKAGES, has_packages_of_rpm};
use crate::model::Size;

const ZYPPER: &str = "usr/bin/zypper";
const NO_ARCHITECTURE: &str = "(none)";

pub(super) const RPM: PackageManager = PackageManager {
    source: Source::Dnf,
    owners: &RPM_OWNERS,
    read_owners,
};

pub(super) fn list(machine: &Machine, survey: &Survey) -> Installed {
    if !has_packages_of_rpm(machine.root) {
        return Installed::default();
    }
    let uses_zypper = machine.local.resolve(&machine.root.join(ZYPPER)).is_ok();
    let source = if uses_zypper {
        Source::Zypper
    } else {
        Source::Dnf
    };
    let manager = PackageManager { source, ..RPM };
    match machine.ask_about_everything(&RPM_PACKAGES) {
        Ok(Some(answer)) => {
            let mut packages = read_packages(&answer);
            let marks = read_marks(machine, source);
            for package in &mut packages.read {
                package.marking = marks.find(leave_out_architecture(source, &package.name));
            }
            sort_packages(machine, &manager, packages, survey)
        }
        Ok(None) => Installed::default(),
        Err(why) => Installed::failed(source, why),
    }
}

pub(super) fn read_packages(answer: &str) -> Entries<Package> {
    Entries::read_all(answer.lines(), read_package)
}

fn read_package(line: &str) -> Option<Package> {
    let [name, architecture, version, size, vendor] = split_columns(line)?;
    Some(Package {
        name: write_name(name, architecture)?,
        version: clean_field(version),
        publisher: clean_field(vendor),
        size: size.parse().map_or(Size::Unknown, Size::Estimated),
        installed_by_hand: None,
        marking: Marking::Unknown,
    })
}

fn write_name(name: &str, architecture: &str) -> Option<String> {
    let name = match architecture {
        NO_ARCHITECTURE => name.to_string(),
        _ => format!("{name}.{architecture}"),
    };
    is_rpm_package(&name).then_some(name)
}

pub(super) fn read_owners(answer: &str) -> Vec<Owner> {
    let rows = answer.lines().filter_map(split_columns);
    let is_owned = |[_, _, file]: &[&str; 3]| file.starts_with('/');
    rows.filter(is_owned)
        .filter_map(|[name, architecture, file]| {
            Some((PathBuf::from(file), write_name(name, architecture)?))
        })
        .collect()
}
