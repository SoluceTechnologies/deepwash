use std::env;
use std::ffi::OsString;
use std::path::PathBuf;

use super::PlatformError;
use super::system::{locate_dirs, resolve_path};

pub(super) const OWN_FOLDER_NAME: &str = "deepwash";

pub(crate) type VariableLookup<'a> = &'a dyn Fn(&str) -> Option<OsString>;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Dirs {
    pub home: PathBuf,
    pub config: PathBuf,
    pub state: PathBuf,
    pub cache: PathBuf,
}

impl Dirs {
    pub fn from_env() -> Result<Self, PlatformError> {
        locate_dirs(&|name| env::var_os(name))
    }
}

pub(super) fn read_required_folder(
    variables: VariableLookup,
    variable: &'static str,
) -> Result<PathBuf, PlatformError> {
    let folder = variables(variable)
        .map(PathBuf::from)
        .ok_or(PlatformError::VariableNotSet { variable })?;
    if folder.is_absolute() {
        Ok(folder)
    } else {
        Err(PlatformError::VariableNotAbsolute { variable, folder })
    }
}

pub(super) fn resolve_home(folder: PathBuf) -> Result<PathBuf, PlatformError> {
    resolve_path(&folder).map_err(|source| PlatformError::HomeNotReachable { folder, source })
}

#[cfg(test)]
mod tests;
