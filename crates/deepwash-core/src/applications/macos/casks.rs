use std::path::{Path, PathBuf};

use crate::applications::fields::{Entries, clean_field};
use crate::applications::machine::Machine;
use crate::applications::names::is_cask;
use crate::applications::{Application, Identifier, Installed, Source};
use crate::exec::CASKS;

const CASK_FOLDERS: [&str; 2] = ["opt/homebrew/Caskroom", "usr/local/Caskroom"];

struct Cask {
    token: String,
    version: Option<String>,
}

pub(super) fn name_casks(machine: &Machine, installed: &mut Installed) {
    let folders = CASK_FOLDERS.map(|folder| machine.root.join(folder));
    let answer = match machine.ask_about_everything(&CASKS) {
        Ok(Some(answer)) => answer,
        Ok(None) => {
            if folders.iter().any(|folder| folder.exists()) {
                let why =
                    "Homebrew installed casks here, but brew was not found in the folders of PATH";
                installed.add_problem(Source::Cask, why);
            }
            return;
        }
        Err(why) => return installed.add_problem(Source::Cask, why),
    };
    let casks = Entries::read_all(answer.lines(), read_cask);
    if let Some(why) = casks.explain_damage() {
        installed.add_problem(Source::Cask, why);
    }
    for cask in casks.read {
        let bundles = list_linked_places(machine, &folders, &cask.token);
        let applications = installed.applications.iter_mut();
        let own = applications.filter(|found| {
            let place = found.place.as_ref();
            place.is_some_and(|place| bundles.contains(place))
        });
        let package = Identifier::Package(cask.token.clone());
        let mut has_bundle = false;
        for application in own {
            application.source = Source::Cask;
            application.identifiers.push(package.clone());
            has_bundle = true;
        }
        if !has_bundle {
            installed.applications.push(Application {
                version: cask.version,
                identifiers: vec![package],
                ..Application::new(Source::Cask, cask.token)
            });
        }
    }
}

fn read_cask(line: &str) -> Option<Cask> {
    let (token, versions) = line.split_once(' ').unwrap_or((line, ""));
    is_cask(token).then(|| Cask {
        token: token.to_string(),
        version: clean_field(versions),
    })
}

fn list_linked_places(machine: &Machine, folders: &[PathBuf], token: &str) -> Vec<PathBuf> {
    let list = |folder: &Path| machine.local.list_folder(folder).unwrap_or_default();
    let versions = folders.iter().flat_map(|folder| list(&folder.join(token)));
    let entries = versions.flat_map(|version| list(&version));
    entries
        .filter_map(|entry| machine.local.resolve(&entry).ok())
        .collect()
}
