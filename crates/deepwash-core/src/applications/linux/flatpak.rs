use std::path::{Path, PathBuf};

use super::desktop_entries::read_name;
use super::flatpak_deployment::read_deployment;
use crate::applications::local_paths::NotLocal;
use crate::applications::machine::Machine;
use crate::applications::names::is_flatpak_reference;
use crate::applications::{Application, Identifier, Installed, Locked, Source, TraceKind};
use crate::sanitize::clean_text;

const APPLICATIONS: &str = "app";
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
    is_usual: bool,
}

pub(super) fn list(machine: &Machine) -> Installed {
    let mut installed = Installed::default();
    let mut is_any_here = false;
    for installation in list_installations(machine, &mut installed) {
        let applications = installation.folder.join(APPLICATIONS);
        match machine.local.is_folder(&applications) {
            Ok(_) => {
                is_any_here = true;
                for branch in list_deployed(machine, &applications, &mut installed) {
                    add_deployed(machine, &installation, &branch, &mut installed);
                }
            }
            Err(NotLocal::Missing) => {}
            Err(problem) => add_problem(&mut installed, &applications, &problem.to_string()),
        }
    }
    let data = machine.home.join(DATA);
    match machine.local.holds_something(&data) {
        Ok(true) if !is_any_here => {
            let why = "belongs to Flatpak applications, but no Flatpak installation was found";
            add_problem(&mut installed, &data, why);
        }
        Ok(_) => {}
        Err(problem) => add_problem(&mut installed, &data, &problem.to_string()),
    }
    installed.tell_when_whole(TraceKind::FlatpakData)
}

fn add_problem(installed: &mut Installed, place: &Path, why: &str) {
    let shown = clean_text(place.as_os_str());
    installed.add_problem(FLATPAK, format!("'{shown}' {why}"));
}

fn list_installations(machine: &Machine, installed: &mut Installed) -> Vec<Installation> {
    let data = machine.choose_folder("XDG_DATA_HOME", machine.home.join(".local/share"));
    let own = machine.choose_folder("FLATPAK_USER_DIR", data.join("flatpak"));
    let system = machine.choose_folder("FLATPAK_SYSTEM_DIR", machine.root.join("var/lib/flatpak"));
    let settings = machine.choose_folder("FLATPAK_CONFIG_DIR", machine.root.join("etc/flatpak"));
    let settings = settings.join(OTHER_INSTALLATIONS);
    let usual = |folder, user| Installation {
        folder,
        user,
        is_usual: true,
    };
    let mut installations = vec![usual(system, false), usual(own, true)];
    match read_settings(machine, &settings) {
        Ok(folders) => installations.extend(folders.into_iter().map(|folder| Installation {
            folder,
            user: false,
            is_usual: false,
        })),
        Err(NotLocal::Missing) => {}
        Err(problem) => add_problem(installed, &settings, &problem.to_string()),
    }
    installations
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
    applications: &Path,
    installed: &mut Installed,
) -> Vec<PathBuf> {
    let mut list = |folder: &PathBuf| match machine.local.list_folder(folder) {
        Ok(entries) => entries,
        Err(problem) => {
            add_problem(installed, folder, &problem.to_string());
            Vec::new()
        }
    };
    let mut folders = vec![applications.to_path_buf()];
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
    match machine.local.resolve(&deployed) {
        Ok(_) => {}
        Err(NotLocal::Missing) => return,
        Err(problem) => return add_problem(installed, &deployed, &problem.to_string()),
    }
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
        size: deployment.size,
        identifiers: vec![
            Identifier::FlatpakId(identifier.to_string()),
            Identifier::Package(reference.to_string()),
        ],
        locked: (!installation.is_usual).then_some(Locked::NoUninstaller),
        ..Application::new(source, name.unwrap_or_else(|| identifier.to_string()))
    });
}
