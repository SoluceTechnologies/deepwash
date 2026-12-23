use std::ffi::OsStr;
use std::path::{Path, PathBuf};

use super::GateError;
use crate::platform::resolve_path;

pub(super) fn locate_sandbox(value: &OsStr) -> Result<PathBuf, GateError> {
    let folder = Path::new(value);
    let refuse = |problem| GateError::UnusableSandbox {
        folder: folder.to_path_buf(),
        problem,
    };
    if value.is_empty() {
        return Err(refuse("is empty"));
    }
    if !folder.is_absolute() {
        return Err(refuse("is not a full path"));
    }
    resolve_path(folder)
        .ok()
        .filter(|resolved| resolved.is_dir())
        .ok_or_else(|| refuse("is not a folder that can be reached"))
}
