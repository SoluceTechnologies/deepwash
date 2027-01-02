use std::path::{Path, PathBuf};

use super::TrashError;
use crate::model::FileIdentity;
use crate::platform::Dirs;

const NOT_AVAILABLE: &str = "moving to the Recycle Bin is not available on Windows, because Windows may destroy a file that it said it would keep. Move it there in your file manager, or remove it for good on purpose";

pub(super) fn locate(_dirs: &Dirs) -> Result<PathBuf, String> {
    Err(NOT_AVAILABLE.into())
}

pub(super) fn check(
    _trash: &Path,
    path: &Path,
    _identity: &FileIdentity,
) -> Result<(), TrashError> {
    Err(TrashError::refuse(path, NOT_AVAILABLE))
}

pub(super) fn move_there(
    _trash: &Path,
    path: &Path,
    _identity: &FileIdentity,
) -> Result<PathBuf, TrashError> {
    Err(TrashError::refuse(path, NOT_AVAILABLE))
}
