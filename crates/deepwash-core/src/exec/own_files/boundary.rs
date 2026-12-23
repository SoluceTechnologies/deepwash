use std::path::{Component, Path};

use super::OwnFileError;
use crate::platform::Dirs;

pub(super) fn check_is_own_file(dirs: &Dirs, file: &Path) -> Result<(), OwnFileError> {
    let has_parent_step = file
        .components()
        .any(|component| component == Component::ParentDir);
    let is_in_own_folder = [&dirs.config, &dirs.state, &dirs.cache]
        .into_iter()
        .any(|folder| folder.is_absolute() && file != folder && file.starts_with(folder));
    if is_in_own_folder && !has_parent_step {
        Ok(())
    } else {
        Err(OwnFileError::OutsideOwnFolders {
            file: file.to_path_buf(),
        })
    }
}
