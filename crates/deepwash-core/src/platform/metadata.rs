use std::ffi::OsString;
use std::time::SystemTime;

use crate::model::FileIdentity;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    File,
    Dir,
    Symlink,
    Other,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Meta {
    pub identity: FileIdentity,
    pub kind: Kind,
    pub allocated: Option<u64>,
    pub len: u64,
    pub links: Option<u64>,
    pub modified: SystemTime,
    pub owner_is_me: Option<bool>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DirEntryMeta {
    pub name: OsString,
    pub meta: Meta,
}

#[cfg(test)]
#[allow(
    clippy::disallowed_methods,
    reason = "tests replace a folder inside their own temporary folder"
)]
mod tests;
