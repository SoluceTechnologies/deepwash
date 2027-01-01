use std::collections::{BTreeSet, HashMap, HashSet};
use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use super::desktop_entries::{DesktopEntries, DesktopEntry, choose_name, read_folder};
use super::needed_files::{Needed, Otherwise, list_needed_files};
use crate::applications::fields::Entries;
use crate::applications::local_paths::NotLocal;
use crate::applications::machine::Machine;
use crate::applications::{
    Application, Identifier, Installed, Marking, Source, leave_out_architecture,
};
use crate::exec::Question;
use crate::model::Size;
use crate::sanitize::clean_text;
use crate::scan::locking::lock;

const ENTRIES: &str = "usr/share/applications";
const OWN_ENTRIES: &str = "usr/local/share/applications";
const IMAGE_MARK: &str = "run/ostree-booted";
const PART_OF_AN_IMAGE: &str =
    "it is a part of the image of this system, which a package manager cannot change";
const PATTERN_MARKS: &[u8] = br"*?[\";

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Package {
    pub name: String,
    pub version: Option<String>,
    pub publisher: Option<String>,
    pub size: Size,
    pub installed_by_hand: Option<bool>,
    pub marking: Marking,
}

pub(super) type Owner = (PathBuf, String);

pub(super) struct PackageManager {
    pub source: Source,
    pub owners: &'static Question,
    pub read_owners: fn(&str) -> Vec<Owner>,
}

pub(super) struct Survey {
    entries: DesktopEntries,
    needed: Result<Vec<Needed>, String>,
    is_an_image: bool,
    owned_entries: Mutex<HashSet<PathBuf>>,
}

impl Survey {
    pub fn read(machine: &Machine) -> Self {
        Self {
            entries: read_entries(machine),
            needed: list_needed_files(machine),
            is_an_image: is_an_image(machine),
            owned_entries: Mutex::default(),
        }
    }

    pub fn list_unowned_entries(&self) -> impl Iterator<Item = &DesktopEntry> {
        let owned = lock(&self.owned_entries).clone();
        let entries = self.entries.visible.iter();
        entries.filter(move |entry| !owned.contains(&entry.file))
    }
}

fn read_entries(machine: &Machine) -> DesktopEntries {
    let mut entries = read_folder(&machine.local, &machine.root.join(ENTRIES));
    let own = read_folder(&machine.local, &machine.root.join(OWN_ENTRIES));
    entries.visible.extend(own.visible);
    entries.problems.extend(own.problems);
    entries
}

fn is_an_image(machine: &Machine) -> bool {
    let mark = machine.local.resolve(&machine.root.join(IMAGE_MARK));
    !matches!(mark, Err(NotLocal::Missing))
}

pub(super) fn sort_packages(
    machine: &Machine,
    manager: &PackageManager,
    packages: Entries<Package>,
    survey: &Survey,
) -> Installed {
    let mut installed = Installed::default();
    let source = manager.source;
    if let Some(why) = packages.explain_damage() {
        installed.add_problem(source, why);
    }
    let mut packages = packages.read;
    if packages.is_empty() {
        return installed;
    }
    let entries = &survey.entries;
    for problem in entries.problems.iter().chain(survey.needed.as_ref().err()) {
        installed.add_problem(source, problem);
    }
    let places = entries.visible.iter().flat_map(list_places);
    for odd in places.filter(|file| !is_plain(file)) {
        let shown = clean_text(odd.as_os_str());
        let why = format!("Nobody can be asked which package owns '{shown}'");
        installed.add_problem(source, why);
    }
    let owners = find_owners(machine, manager, survey).unwrap_or_else(|why| {
        installed.add_problem(source, why);
        Vec::new()
    });
    mark_needed(source, &mut packages, &owners, survey);
    let mut owned = match_entries(&owners, &entries.visible);
    if owned.is_empty() && !entries.visible.is_empty() && !owners.is_empty() {
        installed.add_problem(
            source,
            "No package owns a desktop entry, which cannot be right",
        );
    }
    let own_files = owned.values().flatten().map(|entry| entry.file.clone());
    lock(&survey.owned_entries).extend(own_files);
    for mut package in packages {
        if survey.is_an_image {
            package.marking = Marking::Needed(PART_OF_AN_IMAGE);
        }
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
    survey: &Survey,
) -> Result<Vec<Owner>, String> {
    let needed = survey.needed.iter().flatten();
    let needed = needed.flat_map(Needed::list_places_to_ask);
    let files = survey.entries.visible.iter().flat_map(list_places);
    let files: BTreeSet<&Path> = files.chain(needed).filter(|file| is_plain(file)).collect();
    if files.is_empty() {
        return Ok(Vec::new());
    }
    let files: Vec<&OsStr> = files.iter().map(|file| file.as_os_str()).collect();
    let answer = (machine.ask)(manager.owners, &files).map_err(|error| error.to_string())?;
    let owners = (manager.read_owners)(&String::from_utf8_lossy(&answer));
    if owners.is_empty() {
        return Err("No package owns a file of the system, which cannot be right".into());
    }
    Ok(owners)
}

fn mark_needed(source: Source, packages: &mut [Package], owners: &[Owner], survey: &Survey) {
    let list_owners = |places: &BTreeSet<PathBuf>| -> HashSet<&str> {
        let owners = owners.iter().filter(|(file, _)| places.contains(file));
        owners.map(|(_, package)| package.as_str()).collect()
    };
    let mut is_everything_locked = survey.needed.is_err();
    for needed in survey.needed.iter().flatten() {
        let owners = list_owners(&needed.places);
        if !owners.is_empty() {
            lock_packages(packages, needed.reason, |name| owners.contains(name));
            continue;
        }
        match &needed.without_owner {
            Otherwise::Nothing => {}
            Otherwise::Everything => is_everything_locked = true,
            Otherwise::OwnersOf(places, reason) => {
                let owners = list_owners(places);
                lock_packages(packages, reason, |name| owners.contains(name));
            }
            Otherwise::PackagesNamed(names, reason) => lock_packages(packages, reason, |name| {
                names.contains(leave_out_architecture(source, name))
            }),
        }
    }
    for package in packages {
        if is_everything_locked && package.marking == Marking::Ordinary {
            package.marking = Marking::Unknown;
        }
    }
}

fn lock_packages(packages: &mut [Package], reason: &'static str, is_needed: impl Fn(&str) -> bool) {
    for package in packages {
        if is_needed(&package.name) {
            package.marking = Marking::Needed(reason);
        }
    }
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
            marking: self.marking,
            identifiers: vec![Identifier::Package(self.name)],
            ..Application::new(source, name)
        }
    }
}
