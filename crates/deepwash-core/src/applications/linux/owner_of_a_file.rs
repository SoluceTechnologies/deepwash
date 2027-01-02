use std::path::Path;

use super::debian::DPKG;
use super::packages::PackageManager;
use super::pacman::PACMAN;
use super::rpm::RPM;
use crate::applications::{Ask, Source};
use crate::exec::{PACMAN_OWNER_OF_ONE_FILE, ProbeError};

const NOBODY_FOR_RPM: &str = "is not owned by any package";
const NOBODY_FOR_PACMAN: &str = "No package owns ";
const PACMAN_FOR_ONE_FILE: PackageManager = PackageManager {
    owners: &PACMAN_OWNER_OF_ONE_FILE,
    ..PACMAN
};

pub(crate) fn find_package_of(file: &Path, ask: Ask) -> Result<Option<(Source, String)>, String> {
    for manager in [DPKG, RPM, PACMAN_FOR_ONE_FILE] {
        let answer = match ask(manager.owners, &[file.as_os_str()]) {
            Ok(answer) => String::from_utf8_lossy(&answer).into_owned(),
            Err(ProbeError::NotInstalled { .. }) => continue,
            Err(ProbeError::Failed { message, .. })
                if manager.source == Source::Pacman && message.contains(NOBODY_FOR_PACMAN) =>
            {
                continue;
            }
            Err(error) => return Err(error.to_string()),
        };
        let mut owners = (manager.read_owners)(&answer).into_iter();
        if let Some((_, package)) = owners.find(|(owned, _)| owned == file) {
            return Ok(Some((manager.source, package)));
        }
        let is_told = match manager.source {
            Source::Dnf => answer.contains(NOBODY_FOR_RPM),
            Source::Pacman => false,
            _ => true,
        };
        if !is_told {
            let program = manager.owners.name();
            return Err(format!("the answer of '{program}' was not understood"));
        }
    }
    Ok(None)
}
