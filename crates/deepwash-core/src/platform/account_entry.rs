use std::ffi::OsString;
use std::path::PathBuf;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct AccountEntry {
    pub name: OsString,
    pub home: PathBuf,
}
