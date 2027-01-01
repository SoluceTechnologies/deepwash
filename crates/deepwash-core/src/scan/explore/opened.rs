use std::collections::HashMap;
use std::ffi::{OsStr, OsString};
use std::io;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use super::listing::{Listed, list_folder};
use super::node::{FolderFacts, FolderId, FolderState};
use super::tree::Tree;
use crate::model::Size;
use crate::platform::{DirEntryMeta, Kind, Meta, Mounts};
use crate::scan::folder::Folder;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EntryKind {
    Folder(FolderState),
    FolderNotWalked,
    File,
    Link,
    Special,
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
    pub shown: Option<Meta>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OpenedFolder {
    pub path: PathBuf,
    pub facts: FolderFacts,
    pub entries: Vec<FolderEntry>,
    pub problem: Option<String>,
}

pub struct ListedEntries {
    entries: Vec<DirEntryMeta>,
    problem: Option<io::Error>,
}

pub fn list_entries(path: &Path, mounts: &Mounts) -> ListedEntries {
    let folder = Folder::start(path.to_path_buf(), mounts);
    let mut entries = Vec::new();
    let mut unreadable = None;
    let outcome = list_folder(&folder, mounts, &mut |listed| match listed {
        Listed::Entry(entry) => entries.push(entry),
        Listed::MountPoint(_) => {}
        Listed::Unreadable => {
            unreadable = Some(io::Error::other("a part of it cannot be read"));
        }
    });
    ListedEntries {
        entries,
        problem: outcome.err().or(unreadable),
    }
}

impl ListedEntries {
    pub fn join(&self, tree: &Tree, folder: FolderId) -> OpenedFolder {
        let (folders, others): (Vec<&DirEntryMeta>, Vec<&DirEntryMeta>) = self
            .entries
            .iter()
            .partition(|entry| entry.meta.kind == Kind::Dir);
        let mut not_walked: HashMap<&OsStr, &Meta> = folders
            .into_iter()
            .map(|entry| (entry.name.as_os_str(), &entry.meta))
            .collect();
        let mut entries = Vec::with_capacity(self.entries.len());
        for id in tree.list_subfolders(folder) {
            let Some(name) = tree.find_name(id) else {
                continue;
            };
            let shown = not_walked.remove(name);
            let facts = tree.read(id);
            let is_mounted = matches!(facts.state, FolderState::MountPoint { .. });
            if shown.is_some() || is_mounted || self.problem.is_some() {
                entries.push(describe_folder(name, id, facts, shown));
            }
        }
        let found_later = not_walked.into_iter();
        entries.extend(found_later.map(|(name, shown)| FolderEntry {
            newest: None,
            size: Size::Unknown,
            ..describe_other(name, shown, EntryKind::FolderNotWalked)
        }));
        entries.extend(others.into_iter().map(|entry| {
            let kind = match entry.meta.kind {
                Kind::File => EntryKind::File,
                Kind::Symlink => EntryKind::Link,
                Kind::Dir | Kind::Other => EntryKind::Special,
            };
            describe_other(&entry.name, &entry.meta, kind)
        }));
        OpenedFolder {
            path: tree.find_path(folder),
            facts: tree.read(folder),
            entries,
            problem: self.problem.as_ref().map(ToString::to_string),
        }
    }
}

fn describe_folder(
    name: &OsStr,
    id: FolderId,
    facts: FolderFacts,
    shown: Option<&Meta>,
) -> FolderEntry {
    FolderEntry {
        name: name.to_os_string(),
        id: Some(id),
        kind: EntryKind::Folder(facts.state),
        size: facts.size,
        files: facts.files,
        newest: facts.newest,
        holds_shared_files: facts.holds_shared_files,
        shown: shown.cloned(),
    }
}

fn describe_other(name: &OsStr, shown: &Meta, kind: EntryKind) -> FolderEntry {
    FolderEntry {
        name: name.to_os_string(),
        id: None,
        kind,
        size: shown.allocated.map_or(Size::Unknown, Size::Exact),
        files: 0,
        newest: Some(shown.modified),
        holds_shared_files: shown.links.is_some_and(|names| names > 1),
        shown: Some(shown.clone()),
    }
}
