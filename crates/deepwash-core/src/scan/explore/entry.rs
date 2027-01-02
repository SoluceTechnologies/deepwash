use std::cmp::{Ordering, Reverse};
use std::ffi::{OsStr, OsString};
use std::path::Path;
use std::time::SystemTime;

use super::biggest::BigFile;
use super::node::{FolderFacts, FolderId, FolderState};
use crate::model::Size;
use crate::platform::{Kind, Meta};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EntryKind {
    Folder(FolderState),
    FolderNotWalked,
    File,
    Link,
    Special,
}

impl EntryKind {
    pub fn is_folder(self) -> bool {
        matches!(self, Self::Folder(_) | Self::FolderNotWalked)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FolderEntry {
    pub name: OsString,
    pub id: Option<FolderId>,
    pub kind: EntryKind,
    pub size: Size,
    pub files: u64,
    pub newest: Option<SystemTime>,
    pub holds_shared_files: bool,
    pub imprint: u64,
    pub shown: Option<Meta>,
}

impl FolderEntry {
    pub fn compare_sizes(&self, other: &Self) -> Ordering {
        let rank = |size: Size| (size == Size::Unknown, Reverse(size.known_bytes()));
        rank(self.size).cmp(&rank(other.size))
    }

    pub fn describe_big_file(file: &BigFile, root: &Path) -> Self {
        let inside = file.path.strip_prefix(root).unwrap_or(&file.path);
        Self {
            size: Size::Exact(file.size),
            ..Self::describe_alone(inside.as_os_str(), &file.shown)
        }
    }

    pub(super) fn describe_folder(
        name: &OsStr,
        id: FolderId,
        facts: FolderFacts,
        shown: Option<&Meta>,
    ) -> Self {
        Self {
            name: name.to_os_string(),
            id: Some(id),
            kind: EntryKind::Folder(facts.state),
            size: facts.size,
            files: facts.files,
            newest: facts.newest,
            holds_shared_files: facts.holds_shared_files,
            imprint: facts.imprint,
            shown: shown.cloned(),
        }
    }

    pub(super) fn describe_mount_point(name: &OsStr, is_remote: bool) -> Self {
        Self {
            name: name.to_os_string(),
            id: None,
            kind: EntryKind::Folder(FolderState::MountPoint { is_remote }),
            size: Size::Unknown,
            files: 0,
            newest: None,
            holds_shared_files: false,
            imprint: 0,
            shown: None,
        }
    }

    pub(super) fn describe_alone(name: &OsStr, shown: &Meta) -> Self {
        let kind = match shown.kind {
            Kind::Dir => EntryKind::FolderNotWalked,
            Kind::File => EntryKind::File,
            Kind::Symlink => EntryKind::Link,
            Kind::Other => EntryKind::Special,
        };
        let is_folder = kind.is_folder();
        let size = shown.allocated.map_or(Size::Unknown, Size::Exact);
        Self {
            name: name.to_os_string(),
            id: None,
            kind,
            size: if is_folder { Size::Unknown } else { size },
            files: 0,
            newest: (!is_folder).then_some(shown.modified),
            holds_shared_files: !is_folder && shown.links.is_some_and(|names| names > 1),
            imprint: 0,
            shown: Some(shown.clone()),
        }
    }
}
