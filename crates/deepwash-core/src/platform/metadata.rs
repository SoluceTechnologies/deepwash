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
    pub status_changed: Option<SystemTime>,
    pub owner_is_me: Option<bool>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DirEntryMeta {
    pub name: OsString,
    pub meta: Meta,
}

impl Meta {
    pub(crate) fn of_a_mount_point() -> Self {
        Self {
            identity: FileIdentity::NEVER_ASKED,
            kind: Kind::Other,
            allocated: None,
            len: 0,
            links: None,
            modified: SystemTime::UNIX_EPOCH,
            status_changed: None,
            owner_is_me: None,
        }
    }

    pub(crate) fn find_own_status_change(&self) -> Option<SystemTime> {
        let has_one_name = self.links.is_none_or(|names| names <= 1);
        self.status_changed.filter(|_| has_one_name)
    }

    pub(crate) fn was_asked(&self) -> bool {
        self.identity != FileIdentity::NEVER_ASKED
    }
}

impl DirEntryMeta {
    pub(crate) fn of_a_mount_point(name: OsString) -> Self {
        Self {
            name,
            meta: Meta::of_a_mount_point(),
        }
    }
}

#[cfg(test)]
#[allow(
    clippy::disallowed_methods,
    reason = "tests replace a folder inside their own temporary folder"
)]
mod tests;
