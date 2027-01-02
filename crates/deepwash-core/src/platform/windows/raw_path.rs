use std::ffi::OsString;
use std::os::windows::ffi::{OsStrExt, OsStringExt};
use std::path::{Path, PathBuf};

use crate::platform::raw_path::RawPath;

pub(crate) fn encode_raw_path(path: &Path) -> RawPath {
    RawPath::Units(path.as_os_str().encode_wide().collect())
}

pub(crate) fn decode_raw_path(raw: RawPath) -> Option<PathBuf> {
    match raw {
        RawPath::Units(units) => Some(OsString::from_wide(&units).into()),
        RawPath::Bytes(_) => None,
    }
}
