use std::path::Path;

use super::debian::DPKG;
use super::pacman::PACMAN;
use super::rpm::RPM;
use crate::applications::{Ask, Source};
use crate::exec::ProbeError;

pub(crate) fn find_package_of(file: &Path, ask: Ask) -> Result<Option<(Source, String)>, String> {
    for manager in [DPKG, RPM, PACMAN] {
        let answer = match ask(manager.owners, &[file.as_os_str()]) {
            Ok(answer) => answer,
            Err(ProbeError::NotInstalled { .. }) => continue,
            Err(error) => return Err(error.to_string()),
        };
        let owners = (manager.read_owners)(&String::from_utf8_lossy(&answer));
        let mut owners = owners.into_iter();
        if let Some((_, package)) = owners.find(|(owned, _)| owned == file) {
            return Ok(Some((manager.source, package)));
        }
    }
    Ok(None)
}
