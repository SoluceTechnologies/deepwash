use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use super::GateError;
use super::environment::AccountHomeLookup;
use super::link_chain::list_links_to;
use crate::platform::{Dirs, resolve_path};

pub(super) struct Homes {
    pub dirs: Dirs,
    pub account_home: Option<PathBuf>,
    pub entries: Vec<PathBuf>,
}

pub(super) fn find_homes(
    dirs: &Dirs,
    find_account_home: AccountHomeLookup,
) -> Result<Homes, GateError> {
    let home = resolve_path(&dirs.home).map_err(|source| GateError::HomeNotReachable {
        folder: dirs.home.clone(),
        source,
    })?;
    let mut entries = list_links_to(&dirs.home);
    entries.extend(list_home_entries(&home)?);
    let found_home = look_up_account_home(find_account_home)?;
    let account_home = found_home.as_deref().map(resolve_account_home);
    let account_home = account_home.transpose()?.flatten();
    entries.extend(found_home.iter().flat_map(|home| list_links_to(home)));
    if let Some(other_home) = account_home.as_ref().filter(|other| **other != home) {
        entries.extend(list_home_entries(other_home)?);
    }
    Ok(Homes {
        dirs: Dirs {
            home,
            ..dirs.clone()
        },
        account_home,
        entries,
    })
}

pub(super) fn look_up_account_home(
    find_account_home: AccountHomeLookup,
) -> Result<Option<PathBuf>, GateError> {
    let found = find_account_home().map_err(|source| GateError::UnknownAccount { source })?;
    Ok(found.filter(|folder| folder.is_absolute()))
}

fn resolve_account_home(folder: &Path) -> Result<Option<PathBuf>, GateError> {
    match resolve_path(folder).and_then(|home| Ok((fs::metadata(&home)?.is_dir(), home))) {
        Ok((is_folder, home)) => Ok(is_folder.then_some(home)),
        Err(error) if is_missing(error.kind()) => Ok(None),
        Err(source) => Err(GateError::HomeNotReachable {
            folder: folder.to_path_buf(),
            source,
        }),
    }
}

fn is_missing(problem: io::ErrorKind) -> bool {
    matches!(
        problem,
        io::ErrorKind::NotFound | io::ErrorKind::NotADirectory
    )
}

fn list_home_entries(home: &Path) -> Result<Vec<PathBuf>, GateError> {
    let read_entries = || {
        fs::read_dir(home)?
            .map(|entry| Ok(entry?.path()))
            .collect::<io::Result<_>>()
    };
    read_entries().map_err(|source| GateError::HomeNotReachable {
        folder: home.to_path_buf(),
        source,
    })
}
