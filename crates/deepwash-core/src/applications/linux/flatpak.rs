use std::collections::HashSet;
use std::path::{Path, PathBuf};

use super::desktop_entries::read_name;
use super::flatpak_deployment::read_deployment;
use crate::applications::local_paths::NotLocal;
use crate::applications::machine::Machine;
use crate::applications::names::is_flatpak_reference;
use crate::applications::{Application, Identifier, Installed, Locked, Source, TraceKind};
use crate::sanitize::clean_text;

const APPLICATIONS: &str = "app";
const OWN_INSTALLATION: &str = ".local/share/flatpak";
const SNAPS: &str = "snap";
const LEVELS_OF_A_SNAP: [&str; 2] = ["name", "revision"];
const REPOSITORY: &str = "repo";
const NOTHING_INSIDE: &str =
    "is a named Flatpak installation that holds nothing, as when its disk is not connected";
const LEVELS_OF_A_REFERENCE: [&str; 3] = ["identifier", "architecture", "branch"];
const DEPLOYED: &str = "active";
const DEPLOYMENT: &str = "deploy";
const LARGEST_DEPLOYMENT: u64 = 4_000_000;
const DATA: &str = ".var/app";
const OTHER_INSTALLATIONS: &str = "installations.d";
const LARGEST_SETTINGS: u64 = 1_000_000;
const FLATPAK: Source = Source::Flatpak { user: false };

struct Installation {
    folder: PathBuf,
    user: bool,
    is_used_by_flatpak: bool,
    must_be_there: bool,
}

pub(super) fn list(machine: &Machine) -> Installed {
    let mut installed = Installed::default();
    let mut known = HashSet::new();
    for installation in list_installations(machine, &mut installed) {
        let folder = &installation.folder;
        match machine.local.resolve(folder) {
            Ok(real) if !known.insert(real.clone()) => continue,
            Ok(real) if installation.must_be_there && is_empty(machine, &real) => {
                add_problem(&mut installed, folder, NOTHING_INSIDE);
                continue;
            }
            Ok(_) => {}
            Err(NotLocal::Missing) if !installation.must_be_there => continue,
            Err(problem) => {
                add_problem(&mut installed, folder, &problem.to_string());
                continue;
            }
        }
        for branch in list_deployed(machine, folder, &mut installed) {
            add_deployed(machine, &installation, &branch, &mut installed);
        }
    }
    let data = machine.home.join(DATA);
    match machine.local.holds_something(&data) {
        Ok(true) if known.is_empty() => {
            let why = "belongs to Flatpak applications, but no Flatpak installation was found";
            add_problem(&mut installed, &data, why);
        }
        Ok(_) => {}
        Err(problem) => add_problem(&mut installed, &data, &problem.to_string()),
    }
    installed.tell_when_whole(TraceKind::FlatpakData)
}

fn is_empty(machine: &Machine, installation: &Path) -> bool {
    let is_missing = |name: &str| {
        let found = machine.local.resolve(&installation.join(name));
        matches!(found, Err(NotLocal::Missing))
    };
    is_missing(APPLICATIONS) && is_missing(REPOSITORY)
}

fn add_problem(installed: &mut Installed, place: &Path, why: &str) {
    let shown = clean_text(place.as_os_str());
    installed.add_problem(FLATPAK, format!("'{shown}' {why}"));
}

fn list_installations(machine: &Machine, installed: &mut Installed) -> Vec<Installation> {
    let find = |variable: &str| {
        let folder = (machine.find_variable)(variable).map(PathBuf::from);
        folder.filter(|folder| folder.is_absolute())
    };
    let describe = |folder, user, is_used_by_flatpak, must_be_there| Installation {
        folder,
        user,
        is_used_by_flatpak,
        must_be_there,
    };
    let system = find("FLATPAK_SYSTEM_DIR");
    let own = find("FLATPAK_USER_DIR");
    let data = find("XDG_DATA_HOME");
    let mut installations = Vec::new();
    let usual_system = describe(
        machine.root.join("var/lib/flatpak"),
        false,
        system.is_none(),
        false,
    );
    let usual_own = describe(
        machine.home.join(OWN_INSTALLATION),
        true,
        own.is_none() && data.is_none(),
        false,
    );
    let is_data_folder_used = own.is_none();
    installations.extend(system.map(|folder| describe(folder, false, true, true)));
    installations.extend(own.map(|folder| describe(folder, true, true, true)));
    if let Some(folder) = &data {
        if let Err(problem) = machine.local.resolve(folder) {
            add_problem(installed, folder, &problem.to_string());
        }
        installations.push(describe(
            folder.join("flatpak"),
            true,
            is_data_folder_used,
            false,
        ));
    }
    installations.extend([usual_system, usual_own]);
    let inside_snaps = list_folders_of_data_inside_snaps(machine, installed).into_iter();
    installations.extend(inside_snaps.map(|folder| describe(folder, true, false, false)));
    let settings = find("FLATPAK_CONFIG_DIR").unwrap_or_else(|| machine.root.join("etc/flatpak"));
    let settings = settings.join(OTHER_INSTALLATIONS);
    match read_settings(machine, &settings) {
        Ok(folders) => {
            let folders = folders.into_iter();
            installations.extend(folders.map(|folder| describe(folder, false, false, true)));
        }
        Err(NotLocal::Missing) => {}
        Err(problem) => add_problem(installed, &settings, &problem.to_string()),
    }
    installations
}

fn list_folders_of_data_inside_snaps(machine: &Machine, installed: &mut Installed) -> Vec<PathBuf> {
    let mut folders = vec![machine.home.join(SNAPS)];
    for _ in LEVELS_OF_A_SNAP {
        let mut inside = Vec::new();
        for folder in folders {
            match machine.local.list_folder(&folder) {
                Ok(entries) => {
                    let real_entries = entries.into_iter().filter(|entry| !entry.is_symlink());
                    inside.extend(real_entries);
                }
                Err(NotLocal::Missing) => {}
                Err(problem) => add_problem(installed, &folder, &problem.to_string()),
            }
        }
        folders = inside;
    }
    let data = folders.into_iter();
    data.map(|folder| folder.join(OWN_INSTALLATION)).collect()
}

fn read_settings(machine: &Machine, settings: &Path) -> Result<Vec<PathBuf>, NotLocal> {
    let mut folders = Vec::new();
    for file in machine.local.list_folder(settings)? {
        if file.extension().is_none_or(|ending| ending != "conf") {
            continue;
        }
        let content = machine.local.read_start(&file, LARGEST_SETTINGS)?;
        let content = String::from_utf8_lossy(&content);
        let rows = content.lines().filter_map(|line| line.split_once('='));
        let paths = rows.filter(|(key, _)| key.trim() == "Path");
        folders.extend(paths.map(|(_, path)| PathBuf::from(path.trim())));
    }
    Ok(folders)
}

fn list_deployed(
    machine: &Machine,
    installation: &Path,
    installed: &mut Installed,
) -> Vec<PathBuf> {
    let mut list = |folder: &PathBuf| match machine.local.list_folder(folder) {
        Ok(entries) => entries,
        Err(NotLocal::Missing) => Vec::new(),
        Err(problem) => {
            add_problem(installed, folder, &problem.to_string());
            Vec::new()
        }
    };
    let mut folders = vec![installation.join(APPLICATIONS)];
    for _ in LEVELS_OF_A_REFERENCE {
        folders = folders.iter().flat_map(&mut list).collect();
        folders.retain(|folder| !folder.is_symlink() && folder.is_dir());
    }
    folders
}

fn add_deployed(
    machine: &Machine,
    installation: &Installation,
    branch: &Path,
    installed: &mut Installed,
) {
    let deployed = branch.join(DEPLOYED);
    let place = match machine.local.resolve(&deployed) {
        Ok(place) => place,
        Err(NotLocal::Missing) => return,
        Err(problem) => return add_problem(installed, &deployed, &problem.to_string()),
    };
    let folder = installation.folder.join(APPLICATIONS);
    let reference = branch.strip_prefix(&folder).ok().and_then(Path::to_str);
    let Some(reference) = reference.filter(|reference| is_flatpak_reference(reference)) else {
        return add_problem(installed, branch, "is not the name of an application");
    };
    let identifier = reference.split('/').next().unwrap_or(reference);
    let content = machine
        .local
        .read_start(&deployed.join(DEPLOYMENT), LARGEST_DEPLOYMENT);
    let deployment = read_deployment(&content.unwrap_or_default());
    let entry = format!("export/share/applications/{identifier}.desktop");
    let name = read_name(&machine.local, &deployed.join(entry)).or(deployment.name);
    let source = Source::Flatpak {
        user: installation.user,
    };
    installed.applications.push(Application {
        version: deployment.version,
        publisher: deployment.origin,
        place: Some(place),
        size: deployment.size,
        identifiers: vec![
            Identifier::FlatpakId(identifier.to_string()),
            Identifier::Package(reference.to_string()),
        ],
        locked: (!installation.is_used_by_flatpak).then_some(Locked::NoUninstaller),
        ..Application::new(source, name.unwrap_or_else(|| identifier.to_string()))
    });
}
