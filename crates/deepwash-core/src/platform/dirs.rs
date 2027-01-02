use std::env;
use std::ffi::OsString;
use std::io;
use std::path::{Path, PathBuf};

use super::system::{locate_dirs, resolve_path};
use super::{PlatformError, is_elevated_by_sudo, metadata, read_account_home};

pub(super) const OWN_FOLDER_NAME: &str = "deepwash";
const HOME_OF_AN_ACCOUNT: &str = "HOME";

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
        let dirs = locate_dirs(&|name| env::var_os(name))?;
        if is_elevated_by_sudo() {
            dirs.keep_out_of_other_accounts(is_mine, read_account_home)
        } else {
            Ok(dirs)
        }
    }

    pub(crate) fn of_the_account() -> Result<Self, PlatformError> {
        Self::in_home_of_the_account(read_account_home)
    }

    fn in_home_of_the_account(
        read_account_home: impl Fn() -> io::Result<Option<PathBuf>>,
    ) -> Result<Self, PlatformError> {
        let home = read_account_home().map_err(PlatformError::AccountNotRead)?;
        let home = home.ok_or(PlatformError::AccountWithoutHome)?;
        locate_dirs(&|name| (name == HOME_OF_AN_ACCOUNT).then(|| home.clone().into()))
    }

    fn keep_out_of_other_accounts(
        self,
        is_mine: impl Fn(&Path) -> bool,
        read_account_home: impl Fn() -> io::Result<Option<PathBuf>>,
    ) -> Result<Self, PlatformError> {
        let is_place_mine = |own_folder: &PathBuf| {
            let mut places = own_folder.ancestors().skip(1);
            places.find(|place| place.exists()).is_some_and(&is_mine)
        };
        if [&self.state, &self.cache].into_iter().all(is_place_mine) {
            return Ok(self);
        }
        let own = Self::in_home_of_the_account(read_account_home)?;
        Ok(Self {
            state: own.state,
            cache: own.cache,
            ..self
        })
    }
}

fn is_mine(place: &Path) -> bool {
    metadata(place).is_ok_and(|found| found.owner_is_me == Some(true))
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
