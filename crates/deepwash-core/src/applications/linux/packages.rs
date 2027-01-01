use std::collections::HashMap;
use std::ffi::OsStr;
use std::path::{Path, PathBuf};

use super::desktop_entries::{DesktopEntries, DesktopEntry, choose_name, read_folder};
use crate::applications::fields::Entries;
use crate::applications::machine::Machine;
use crate::applications::{Application, Identifier, Installed, Source};
use crate::exec::Question;
use crate::model::Size;
use crate::sanitize::clean_text;

const ENTRIES: &str = "usr/share/applications";
const PATTERN_MARKS: &[u8] = br"*?[\";

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Package {
    pub name: String,
    pub version: Option<String>,
    pub publisher: Option<String>,
    pub size: Size,
    pub installed_by_hand: Option<bool>,
}

pub(super) type Owner = (PathBuf, String);

pub(super) struct PackageManager {
    pub source: Source,
    pub owners: &'static Question,
    pub read_owners: fn(&str) -> Vec<Owner>,
}

pub(super) fn list_entries(machine: &Machine) -> DesktopEntries {
    read_folder(&machine.local, &machine.root.join(ENTRIES))
}

pub(super) fn sort_packages(
    machine: &Machine,
    manager: &PackageManager,
    packages: Entries<Package>,
    entries: &DesktopEntries,
) -> Installed {
    let mut installed = Installed::default();
    let source = manager.source;
    if let Some(why) = packages.explain_damage() {
        installed.add_problem(source, why);
    }
    if packages.read.is_empty() {
        return installed;
    }
    for problem in &entries.problems {
        installed.add_problem(source, problem);
    }
    let places = entries.visible.iter().flat_map(list_places);
    for odd in places.filter(|file| !is_plain(file)) {
        let shown = clean_text(odd.as_os_str());
        let why = format!("Nobody can be asked which package owns '{shown}'");
        installed.add_problem(source, why);
    }
    let owners = find_owners(machine, manager, &entries.visible).unwrap_or_else(|why| {
        installed.add_problem(source, why);
        Vec::new()
    });
    let mut owned = match_entries(&owners, &entries.visible);
    for package in packages.read {
        let entries = owned.remove(package.name.as_str());
        let shown_name = choose_name(&package.name, entries.as_deref().unwrap_or_default());
        let application = package.describe(source, shown_name);
        if entries.is_some() {
            installed.applications.push(application);
        } else {
            installed.others.push(application);
        }
    }
    installed
}

fn find_owners(
    machine: &Machine,
    manager: &PackageManager,
    entries: &[DesktopEntry],
) -> Result<Vec<Owner>, String> {
    let files = entries.iter().flat_map(list_places);
    let plain: Vec<&Path> = files.filter(|file| is_plain(file)).collect();
    if plain.is_empty() {
        return Ok(Vec::new());
    }
    let files: Vec<&OsStr> = plain.iter().map(|file| file.as_os_str()).collect();
    let answer = (machine.ask)(manager.owners, &files).map_err(|error| error.to_string())?;
    let owners = (manager.read_owners)(&String::from_utf8_lossy(&answer));
    if owners.is_empty() {
        return Err("No package owns a desktop entry, which cannot be right".into());
    }
    Ok(owners)
}

fn list_places(entry: &DesktopEntry) -> impl Iterator<Item = &Path> {
    let real = (entry.real_file != entry.file).then_some(entry.real_file.as_path());
    std::iter::once(entry.file.as_path()).chain(real)
}

fn is_plain(file: &Path) -> bool {
    let mut bytes = file.as_os_str().as_encoded_bytes().iter();
    !bytes.any(|byte| byte.is_ascii_control() || PATTERN_MARKS.contains(byte))
}

fn match_entries<'a>(
    owners: &'a [Owner],
    entries: &'a [DesktopEntry],
) -> HashMap<&'a str, Vec<&'a DesktopEntry>> {
    let mut by_place: HashMap<&Path, Vec<&DesktopEntry>> = HashMap::new();
    for entry in entries {
        for place in list_places(entry) {
            by_place.entry(place).or_default().push(entry);
        }
    }
    let mut owned: HashMap<&str, Vec<&DesktopEntry>> = HashMap::new();
    for (file, package) in owners {
        for entry in by_place.get(file.as_path()).into_iter().flatten() {
            let entries = owned.entry(package).or_default();
            if !entries.contains(entry) {
                entries.push(entry);
            }
        }
    }
    owned
}

impl Package {
    fn describe(self, source: Source, name: String) -> Application {
        Application {
            version: self.version,
            publisher: self.publisher,
            size: self.size,
            installed_by_hand: self.installed_by_hand,
            identifiers: vec![Identifier::Package(self.name)],
            ..Application::new(source, name)
        }
    }
}
