use std::path::PathBuf;

use super::desktop_entries::DesktopEntries;
use super::packages::{Owner, Package, PackageManager, sort_packages};
use crate::applications::fields::{Entries, clean_field};
use crate::applications::machine::Machine;
use crate::applications::names::is_pacman_package;
use crate::applications::{Installed, Source};
use crate::exec::{PACMAN_OWNERS, PACMAN_PACKAGES};
use crate::model::Size;
use crate::units::read_human_size;

const BETWEEN_FILE_AND_OWNER: &str = " is owned by ";
const CHOSEN_BY_HAND: &str = "Explicitly installed";

const PACMAN: PackageManager = PackageManager {
    source: Source::Pacman,
    owners: &PACMAN_OWNERS,
    read_owners,
};

pub(super) fn list(machine: &Machine, entries: &DesktopEntries) -> Installed {
    match machine.ask_about_everything(&PACMAN_PACKAGES) {
        Ok(Some(answer)) => sort_packages(machine, &PACMAN, read_packages(&answer), entries),
        Ok(None) => Installed::default(),
        Err(why) => Installed::failed(Source::Pacman, why),
    }
}

pub(super) fn read_packages(answer: &str) -> Entries<Package> {
    let answer = answer.replace('\r', "");
    let blocks = answer.split("\n\n").map(str::trim);
    Entries::read_all(blocks.filter(|block| !block.is_empty()), read_package)
}

fn read_package(block: &str) -> Option<Package> {
    let find = |key: &str| {
        let mut rows = block.lines().filter_map(|line| line.split_once(" : "));
        let (_, value) = rows.find(|(name, _)| name.trim_end() == key)?;
        Some(value.trim())
    };
    let name = find("Name").filter(|name| is_pacman_package(name))?;
    let packager = find("Packager").unwrap_or_default();
    let without_spaces = |written: &str| written.split_whitespace().collect::<String>();
    Some(Package {
        name: name.to_string(),
        version: find("Version").and_then(clean_field),
        publisher: clean_field(packager.split('<').next().unwrap_or_default()),
        size: find("Installed Size").map_or(Size::Unknown, |written| {
            read_human_size(&without_spaces(written))
        }),
        installed_by_hand: find("Install Reason").map(|reason| reason == CHOSEN_BY_HAND),
    })
}

pub(super) fn read_owners(answer: &str) -> Vec<Owner> {
    let lines = answer.lines();
    let rows = lines.filter_map(|line| line.rsplit_once(BETWEEN_FILE_AND_OWNER));
    rows.filter_map(|(file, owner)| {
        let name = owner.split(' ').next()?;
        is_pacman_package(name).then(|| (PathBuf::from(file), name.to_string()))
    })
    .collect()
}
