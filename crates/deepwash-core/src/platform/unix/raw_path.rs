use std::ffi::OsString;
use std::os::unix::ffi::{OsStrExt, OsStringExt};
use std::path::{Path, PathBuf};

use crate::platform::raw_path::RawPath;

pub(crate) fn encode_raw_path(path: &Path) -> RawPath {
    RawPath::Bytes(path.as_os_str().as_bytes().to_vec())
}

pub(crate) fn decode_raw_path(raw: RawPath) -> Option<PathBuf> {
    match raw {
        RawPath::Bytes(bytes) => Some(OsString::from_vec(bytes).into()),
        RawPath::Units(_) => None,
    }
}
