use std::io;
use std::path::PathBuf;

use super::GateError;
use super::environment::AccountHomeLookup;
use crate::platform::{Dirs, resolve_path};

pub(super) fn resolve_home(dirs: &Dirs) -> Result<Dirs, GateError> {
    let home = resolve_path(&dirs.home).map_err(|source| GateError::HomeNotReachable {
        folder: dirs.home.clone(),
        source,
    })?;
    Ok(Dirs {
        home,
        ..dirs.clone()
    })
}

pub(super) fn resolve_account_home(
    find_account_home: AccountHomeLookup,
) -> Result<Option<PathBuf>, GateError> {
    let found = find_account_home().map_err(|source| GateError::UnknownAccount { source })?;
    let Some(folder) = found.filter(|folder| folder.is_absolute()) else {
        return Ok(None);
    };
    match resolve_path(&folder) {
        Ok(home) => Ok(Some(home)),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(source) => Err(GateError::HomeNotReachable { folder, source }),
    }
}
