use std::collections::HashMap;
use std::io::Read;
use std::path::Path;

use super::npm_record::read_npm_packages;
use super::pnpm_record::{add_hoisted_packages, read_pnpm_packages};
use crate::platform::{Kind, Meta, Mounts, metadata, open_ordinary_file};
use crate::providers::remote_way::leads_to_a_remote_mount;

const NPM_RECORD: &str = ".package-lock.json";
const PNPM_STATE: &str = ".modules.yaml";
const PNPM_RECORD: &str = ".pnpm/lock.yaml";
pub const NODE_RECORDS: &[&str] = &[NPM_RECORD, ".yarn-state.yml", ".yarn-integrity", PNPM_STATE];
const LARGEST_RECORD: u64 = 16 * 1024 * 1024;
const PACKAGES_AT_THE_TOP: &str = "node_modules/";
const PACKAGES_INSIDE: &str = "/node_modules/";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Form {
    Any,
    Link,
}

pub type NamedPackages = HashMap<String, HashMap<String, Form>>;

#[derive(Debug)]
pub struct InstallRecord {
    file: &'static str,
    packages_by_folder: NamedPackages,
}

impl InstallRecord {
    pub fn read_all(packages: &Path, mounts: &Mounts) -> Vec<Self> {
        let records = Records { packages, mounts };
        let present = list_near_records(packages, NODE_RECORDS, mounts).into_iter();
        present
            .map(|(file, _)| Self {
                file,
                packages_by_folder: records.read_named_packages(file).unwrap_or_default(),
            })
            .collect()
    }

    pub fn names_packages_at_the_top(&self) -> bool {
        self.file == NPM_RECORD
    }

    pub fn knows_folder(&self, folder: &str) -> bool {
        self.packages_by_folder.contains_key(folder)
    }

    pub fn names(&self, folder: &str, package: &str, kind: Kind) -> bool {
        let packages = self.packages_by_folder.get(folder);
        match packages.and_then(|packages| packages.get(package)) {
            Some(Form::Any) => true,
            Some(Form::Link) => kind == Kind::Symlink,
            None => false,
        }
    }
}

struct Records<'a> {
    packages: &'a Path,
    mounts: &'a Mounts,
}

impl Records<'_> {
    fn read_named_packages(&self, file: &str) -> Option<NamedPackages> {
        match file {
            NPM_RECORD => read_npm_packages(&self.read_text(NPM_RECORD)?),
            PNPM_STATE => {
                let mut named = read_pnpm_packages(&self.read_text(PNPM_RECORD)?)?;
                add_hoisted_packages(&mut named, &self.read_text(PNPM_STATE)?);
                Some(named)
            }
            _ => None,
        }
    }

    fn read_text(&self, file: &str) -> Option<String> {
        let record = self.packages.join(file);
        if leads_to_a_remote_mount(&record, find_folder_around(self.packages), self.mounts) {
            return None;
        }
        let mut text = String::new();
        let file = open_ordinary_file(&record).ok()?;
        let length = file
            .take(LARGEST_RECORD + 1)
            .read_to_string(&mut text)
            .ok()?;
        (length as u64 <= LARGEST_RECORD).then_some(text)
    }
}

pub fn list_near_records(
    packages: &Path,
    files: &'static [&'static str],
    mounts: &Mounts,
) -> Vec<(&'static str, Meta)> {
    let around = find_folder_around(packages);
    if leads_to_a_remote_mount(packages, around, mounts) {
        return Vec::new();
    }
    let places = files.iter().map(|file| (*file, packages.join(file)));
    let near = places.filter(|(_, place)| mounts.find_remote_around(place, around).is_none());
    near.filter_map(|(file, place)| Some((file, metadata(&place).ok()?)))
        .collect()
}

fn find_folder_around(packages: &Path) -> &Path {
    packages.parent().unwrap_or(packages)
}

pub struct PackagePlace<'a> {
    pub folder: &'a str,
    pub name: &'a str,
    pub is_directly_inside: bool,
}

impl<'a> PackagePlace<'a> {
    pub fn parse(place: &'a str) -> Option<Self> {
        let (folder, inside) = match place.strip_prefix(PACKAGES_AT_THE_TOP) {
            Some(inside) => ("", inside),
            None => place.split_once(PACKAGES_INSIDE)?,
        };
        let deeper = inside.split_once(PACKAGES_INSIDE);
        Some(Self {
            folder,
            name: deeper.map_or(inside, |(name, _)| name),
            is_directly_inside: deeper.is_none(),
        })
    }
}
