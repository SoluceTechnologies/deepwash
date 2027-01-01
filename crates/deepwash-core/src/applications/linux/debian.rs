use std::collections::HashSet;
use std::path::PathBuf;

use super::desktop_entries::DesktopEntries;
use super::packages::{Owner, Package, PackageManager, sort_packages};
use crate::applications::fields::{Entries, clean_field, split_columns};
use crate::applications::machine::Machine;
use crate::applications::names::is_debian_package;
use crate::applications::{Installed, Source};
use crate::exec::{DEBIAN_OWNERS, DEBIAN_PACKAGES, DEBIAN_PACKAGES_CHOSEN_BY_HAND};
use crate::model::Size;

const STATUS_OF_GONE_PACKAGES: [&str; 2] = ["not-installed", "config-files"];
const BYTES_IN_THE_UNIT_OF_SIZES: u64 = 1_024;

const DPKG: PackageManager = PackageManager {
    source: Source::Apt,
    owners: &DEBIAN_OWNERS,
    read_owners,
};

pub(super) fn list(machine: &Machine, entries: &DesktopEntries) -> Installed {
    let failed = |why| Installed::failed(Source::Apt, why);
    let answer = match machine.ask_about_everything(&DEBIAN_PACKAGES) {
        Ok(Some(answer)) => answer,
        Ok(None) => return Installed::default(),
        Err(why) => return failed(why),
    };
    let mut packages = read_packages(&answer);
    let chosen = if packages.read.is_empty() {
        Ok(None)
    } else {
        machine.ask_about_everything(&DEBIAN_PACKAGES_CHOSEN_BY_HAND)
    };
    if let Ok(Some(chosen)) = &chosen {
        mark_chosen_by_hand(&mut packages.read, chosen);
    }
    let mut installed = sort_packages(machine, &DPKG, packages, entries);
    installed.merge(chosen.err().map(failed).unwrap_or_default());
    installed
}

pub(super) fn read_packages(answer: &str) -> Entries<Package> {
    let is_here = |line: &&str| {
        let status = line.split('\t').nth(3);
        status.is_none_or(|status| !STATUS_OF_GONE_PACKAGES.contains(&status))
    };
    Entries::read_all(answer.lines().filter(is_here), read_package)
}

fn read_package(line: &str) -> Option<Package> {
    let [
        name,
        version,
        size,
        _status,
        _essential,
        _protected,
        _priority,
        maintainer,
    ] = split_columns(line)?;
    let size = match size {
        "" => Size::Unknown,
        written => {
            let units: u64 = written.parse().ok()?;
            Size::Estimated(units.checked_mul(BYTES_IN_THE_UNIT_OF_SIZES)?)
        }
    };
    is_debian_package(name).then(|| Package {
        name: name.to_string(),
        version: clean_field(version),
        publisher: clean_field(maintainer.split('<').next().unwrap_or_default()),
        size,
        installed_by_hand: None,
    })
}

fn mark_chosen_by_hand(packages: &mut [Package], chosen: &str) {
    let chosen: HashSet<&str> = chosen.lines().map(str::trim).collect();
    for package in packages {
        let name = package.name.as_str();
        let bare_name = name.split(':').next().unwrap_or(name);
        let is_chosen = chosen.contains(name) || chosen.contains(bare_name);
        package.installed_by_hand = Some(is_chosen);
    }
}

pub(super) fn read_owners(answer: &str) -> Vec<Owner> {
    let lines = answer.lines().filter_map(|line| line.split_once(": /"));
    lines
        .flat_map(|(packages, file)| {
            let file = PathBuf::from(format!("/{file}"));
            let packages = packages.split(", ").filter(|name| is_debian_package(name));
            packages.map(move |package| (file.clone(), package.to_string()))
        })
        .collect()
}
