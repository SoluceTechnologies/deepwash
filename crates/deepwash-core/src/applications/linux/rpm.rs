use std::path::PathBuf;

use super::desktop_entries::DesktopEntries;
use super::packages::{Owner, Package, PackageManager, sort_packages};
use crate::applications::fields::{Entries, clean_field, split_columns};
use crate::applications::machine::Machine;
use crate::applications::names::is_rpm_package;
use crate::applications::{Installed, Source};
use crate::exec::{RPM_OWNERS, RPM_PACKAGES};
use crate::model::Size;

const ZYPPER: &str = "usr/bin/zypper";

pub(super) fn list(machine: &Machine, entries: &DesktopEntries) -> Installed {
    let uses_zypper = machine.root.join(ZYPPER).exists();
    let source = if uses_zypper {
        Source::Zypper
    } else {
        Source::Dnf
    };
    let manager = PackageManager {
        source,
        owners: &RPM_OWNERS,
        read_owners,
    };
    match machine.ask_about_everything(&RPM_PACKAGES) {
        Ok(Some(answer)) => sort_packages(machine, &manager, read_packages(&answer), entries),
        Ok(None) => Installed::default(),
        Err(why) => Installed::failed(source, why),
    }
}

pub(super) fn read_packages(answer: &str) -> Entries<Package> {
    Entries::read_all(answer.lines(), read_package)
}

fn read_package(line: &str) -> Option<Package> {
    let [name, version, size, vendor] = split_columns(line)?;
    is_rpm_package(name).then(|| Package {
        name: name.to_string(),
        version: clean_field(version),
        publisher: clean_field(vendor),
        size: size.parse().map_or(Size::Unknown, Size::Estimated),
        installed_by_hand: None,
    })
}

pub(super) fn read_owners(answer: &str) -> Vec<Owner> {
    let rows = answer.lines().filter_map(split_columns);
    let is_owned = |[name, file]: &[&str; 2]| is_rpm_package(name) && file.starts_with('/');
    rows.filter(is_owned)
        .map(|[name, file]| (PathBuf::from(file), name.to_string()))
        .collect()
}
