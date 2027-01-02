use std::collections::HashSet;
use std::path::PathBuf;

use super::packages::{Owner, Package, PackageManager, Survey, sort_packages};
use super::settings_marks::read_marks;
use crate::applications::fields::{Entries, clean_field};
use crate::applications::machine::Machine;
use crate::applications::names::is_pacman_package;
use crate::applications::{Installed, Marking, Source};
use crate::exec::{PACMAN_OWNERS, PACMAN_PACKAGES};
use crate::model::Size;
use crate::units::read_human_size;

const BETWEEN_FILE_AND_OWNER: &str = " is owned by ";
const BASE: &str = "base";
const PART_OF_BASE: &str = "it is a part of the base system";
const CHOSEN_BY_HAND: &str = "Explicitly installed";

pub(super) const PACMAN: PackageManager = PackageManager {
    source: Source::Pacman,
    owners: &PACMAN_OWNERS,
    read_owners,
};

pub(super) fn list(machine: &Machine, survey: &Survey) -> Installed {
    match machine.ask_about_everything(&PACMAN_PACKAGES) {
        Ok(Some(answer)) => {
            let mut packages = read_packages(&answer);
            let marks = read_marks(machine, Source::Pacman);
            for package in &mut packages.read {
                package.marking = match package.marking {
                    Marking::Ordinary => marks.find(&package.name),
                    known => known,
                };
            }
            sort_packages(machine, &PACMAN, packages, survey)
        }
        Ok(None) => Installed::default(),
        Err(why) => Installed::failed(Source::Pacman, why),
    }
}

pub(super) fn read_packages(answer: &str) -> Entries<Package> {
    let answer = answer.replace('\r', "");
    let blocks = answer.split("\n\n").map(str::trim);
    let blocks = blocks.filter(|block| !block.is_empty());
    let base = list_base(blocks.clone());
    Entries::read_all(blocks, |block| read_package(block, &base))
}

pub(crate) fn find_row<'a>(block: &'a str, title: &str) -> Option<&'a str> {
    let mut rows = block.lines().filter_map(|line| line.split_once(" : "));
    let (_, value) = rows.find(|(name, _)| name.trim_end() == title)?;
    Some(value.trim())
}

fn list_base<'a>(blocks: impl Iterator<Item = &'a str>) -> HashSet<&'a str> {
    let mut base = HashSet::new();
    for block in blocks {
        let Some(name) = find_row(block, "Name") else {
            continue;
        };
        let mut groups = find_row(block, "Groups")
            .into_iter()
            .flat_map(str::split_whitespace);
        if name == BASE {
            let needed = find_row(block, "Depends On").unwrap_or_default();
            let needed = needed.split_whitespace();
            base.extend(needed.filter_map(|one| one.split(['<', '>', '=']).next()));
        }
        if name == BASE || groups.any(|group| group == BASE) {
            base.insert(name);
        }
    }
    base
}

fn read_package(block: &str, base: &HashSet<&str>) -> Option<Package> {
    let find = |title: &str| find_row(block, title);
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
        marking: match base {
            base if base.is_empty() => Marking::Unknown,
            base if base.contains(name) => Marking::Needed(PART_OF_BASE),
            _ => Marking::Ordinary,
        },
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
