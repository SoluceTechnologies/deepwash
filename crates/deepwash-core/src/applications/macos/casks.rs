use std::ffi::OsString;
use std::path::{Path, PathBuf};

use super::bundles::{FOLDER, describe_all, is_a_bundle};
use super::nested::list_inside;
use crate::applications::fields::clean_field;
use crate::applications::local_paths::NotLocal;
use crate::applications::machine::Machine;
use crate::applications::names::is_cask;
use crate::applications::{Application, Identifier, Installed, Source};
use crate::sanitize::clean_text;

const CASK_FOLDERS: [&str; 2] = ["opt/homebrew/Caskroom", "usr/local/Caskroom"];

const UTILITIES: &str = "Utilities";

const RECORDS: &str = ".metadata";
const FOLDER_OF_A_RECORD: &str = "Casks";
const RECORD_ENDINGS: [&str; 3] = ["json", "internal.json", "rb"];

pub(super) struct Cask {
    pub token: String,
    pub version: Option<String>,
    pub bundles: Vec<PathBuf>,
    pub folders: Vec<PathBuf>,
}

#[derive(Default)]
struct Linked {
    bundles: Vec<PathBuf>,
    folders: Vec<PathBuf>,
}

pub(super) fn name_casks(machine: &Machine, installed: &mut Installed) {
    for folder in CASK_FOLDERS.map(|folder| machine.root.join(folder)) {
        let tokens = match machine.local.list_folder(&folder) {
            Ok(tokens) => tokens,
            Err(NotLocal::Missing) => continue,
            Err(problem) => {
                add_problem(installed, &folder, &problem.to_string());
                continue;
            }
        };
        for token in tokens {
            match read_cask(machine, &token) {
                Ok(cask) => cask
                    .into_iter()
                    .for_each(|cask| tie(machine, installed, cask)),
                Err(why) => add_problem(installed, &token, &why),
            }
        }
    }
}

fn add_problem(installed: &mut Installed, place: &Path, why: &str) {
    let shown = clean_text(place.as_os_str());
    installed.add_problem(Source::Cask, format!("'{shown}' {why}"));
}

fn read_cask(machine: &Machine, folder: &Path) -> Result<Option<Cask>, String> {
    let name = folder.file_name().and_then(|name| name.to_str());
    let is_hidden = name.is_some_and(|name| name.starts_with('.'));
    if is_hidden || folder.is_symlink() {
        return Ok(None);
    }
    let token = name.filter(|name| is_cask(name));
    let token = token.ok_or("is not the name of a cask")?;
    if !has_record(machine, folder, token)? {
        return Ok(None);
    }
    let versions = machine.local.list_folder(folder);
    let mut versions = versions.map_err(|problem| problem.to_string())?;
    versions.retain(|version| {
        let name = version.file_name().unwrap_or_default();
        !name.as_encoded_bytes().starts_with(b".")
    });
    let Some(newest) = versions.last() else {
        return Ok(None);
    };
    let version = newest
        .file_name()
        .and_then(|name| clean_field(name.to_str()?));
    let mut linked = Linked::default();
    for version in &versions {
        add_linked(machine, version, &mut linked)?;
    }
    linked.bundles.sort();
    linked.bundles.dedup();
    Ok(Some(Cask {
        token: token.to_string(),
        version,
        bundles: linked.bundles,
        folders: linked.folders,
    }))
}

fn has_record(machine: &Machine, folder: &Path, token: &str) -> Result<bool, String> {
    let list = |folder: &PathBuf| match machine.local.list_folder(folder) {
        Err(NotLocal::Missing) => Ok(Vec::new()),
        entries => entries.map_err(|problem| problem.to_string()),
    };
    let records = RECORD_ENDINGS.map(|ending| OsString::from(format!("{token}.{ending}")));
    for version in list(&folder.join(RECORDS))? {
        for date in list(&version)? {
            let files = list(&date.join(FOLDER_OF_A_RECORD))?;
            let mut names = files.iter().filter_map(|file| file.file_name());
            if names.any(|name| records.iter().any(|record| record == name)) {
                return Ok(true);
            }
        }
    }
    Ok(false)
}

fn add_linked(machine: &Machine, version: &Path, linked: &mut Linked) -> Result<(), String> {
    let version = machine.local.resolve(version);
    let version = version.map_err(|problem| problem.to_string())?;
    if !version.is_dir() || is_shared_folder(machine, &version) {
        return Ok(());
    }
    if is_a_bundle(&version) {
        linked.bundles.push(version);
        return Ok(());
    }
    if machine.local.has_mount_below(&version) {
        return Err("holds another disk, which was not read".into());
    }
    let entries = list_inside(&version, |entry| {
        entry.is_link || (entry.is_folder && is_a_bundle(&entry.path))
    });
    let entries = entries.map_err(|error| format!("cannot be read: {error}"))?;
    let mut bundles = Vec::new();
    for entry in entries {
        match machine.local.resolve(&entry) {
            Ok(bundle) if is_a_bundle(&entry) || is_a_bundle(&bundle) => bundles.push(bundle),
            Ok(folder) if is_below_applications(machine, &folder) => linked.folders.push(folder),
            Err(problem) if is_a_bundle(&entry) => return Err(problem.to_string()),
            Ok(_) | Err(_) => {}
        }
    }
    let is_inside_another = |bundle: &PathBuf| {
        let mut others = bundles.iter();
        others.any(|other| other != bundle && bundle.starts_with(other))
    };
    let outermost = bundles.iter().filter(|bundle| !is_inside_another(bundle));
    linked.bundles.extend(outermost.cloned());
    Ok(())
}

fn is_below_applications(machine: &Machine, folder: &Path) -> bool {
    let mut places = list_application_folders(machine).into_iter();
    places.any(|place| folder.starts_with(place)) && !is_shared_folder(machine, folder)
}

fn is_shared_folder(machine: &Machine, folder: &Path) -> bool {
    let mut places = list_application_folders(machine).into_iter();
    places.any(|place| folder == place || folder == place.join(UTILITIES))
}

fn list_application_folders(machine: &Machine) -> [PathBuf; 2] {
    [machine.root, machine.home].map(|place| place.join(FOLDER))
}

pub(super) fn tie(machine: &Machine, installed: &mut Installed, cask: Cask) {
    let is_known = |installed: &Installed, bundle: &PathBuf| {
        let mut known = installed.applications.iter();
        known.any(|found| found.place.as_ref() == Some(bundle))
    };
    let bundles = cask.bundles.iter();
    let elsewhere = bundles.filter(|bundle| !is_known(installed, bundle));
    let elsewhere: Vec<PathBuf> = elsewhere.cloned().collect();
    installed.merge(describe_all(&machine.local, &elsewhere));
    let package = Identifier::Package(cask.token.clone());
    let mut has_bundle = false;
    for application in &mut installed.applications {
        let place = application.place.as_ref();
        let is_linked = |place: &PathBuf| {
            let mut folders = cask.folders.iter();
            cask.bundles.contains(place) || folders.any(|folder| place.starts_with(folder))
        };
        if place.is_some_and(is_linked) {
            application.source = Source::Cask;
            application.locked = None;
            application.identifiers.push(package.clone());
            has_bundle = true;
        }
    }
    if !has_bundle {
        installed.applications.push(Application {
            version: cask.version,
            identifiers: vec![package],
            ..Application::new(Source::Cask, cask.token)
        });
    }
}
