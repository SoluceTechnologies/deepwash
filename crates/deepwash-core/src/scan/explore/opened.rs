use std::collections::HashMap;
use std::ffi::{OsStr, OsString};
use std::io;
use std::path::{Path, PathBuf};

use super::entry::FolderEntry;
use super::node::{FolderFacts, FolderId, FolderState};
use super::tree::Tree;
use crate::model::Size;
use crate::platform::{DirEntryMeta, Kind, Meta, Mounts, metadata};
use crate::scan::folder::Folder;
use crate::scan::listing::{Listed, list_folder};

const PARTLY_LISTED: &str = "a part of it cannot be read";
const ON_ANOTHER_DISK: &str = "another disk was mounted over it after the folders were read";
const REPLACED: &str = "another folder took its place after the folders were read";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OpenedFolder {
    pub path: PathBuf,
    pub facts: FolderFacts,
    pub entries: Vec<FolderEntry>,
    pub problem: Option<String>,
}

struct MountPoint {
    name: OsString,
    is_remote: bool,
}

pub struct ListedEntries {
    folder: FolderId,
    entries: Vec<DirEntryMeta>,
    mount_points: Vec<MountPoint>,
    is_replaced: bool,
    problem: Option<String>,
}

impl Tree {
    pub fn list_entries_now(&self, folder: FolderId) -> ListedEntries {
        match Mounts::load() {
            Ok(mounts) => self.list_entries(folder, &mounts),
            Err(error) => {
                let problem = format!("the mounted disks cannot be listed: {error}");
                ListedEntries::fail(folder, problem)
            }
        }
    }

    pub fn list_entries(&self, folder: FolderId, mounts: &Mounts) -> ListedEntries {
        let path = self.find_path(folder);
        if self.is_on_another_disk(&path, mounts) {
            return ListedEntries::fail(folder, ON_ANOTHER_DISK.into());
        }
        let itself = match metadata(&path) {
            Ok(itself) => itself,
            Err(error) => return ListedEntries::fail(folder, error.to_string()),
        };
        if folder != self.root() && !self.is_same(folder, &itself.identity) {
            return ListedEntries {
                is_replaced: true,
                ..ListedEntries::fail(folder, REPLACED.into())
            };
        }
        let mut listed = ListedEntries {
            problem: None,
            ..ListedEntries::fail(folder, String::new())
        };
        if let Err(error) = listed.read(&Folder::start(path, mounts), mounts) {
            listed.problem = Some(error.to_string());
        }
        listed
    }

    pub fn look_again(&self, path: &Path) -> Option<FolderEntry> {
        self.look_again_beside(path, &Mounts::load().ok()?)
    }

    pub(super) fn look_again_beside(&self, path: &Path, mounts: &Mounts) -> Option<FolderEntry> {
        let root = self.find_path(self.root());
        if path == root || !path.starts_with(&root) || self.is_on_another_disk(path, mounts) {
            return None;
        }
        let (name, shown) = (path.file_name()?, metadata(path).ok()?);
        if shown.kind != Kind::Dir {
            return Some(FolderEntry::describe_alone(name, &shown));
        }
        let folder = self.find_exactly(path)?;
        let is_same = self.is_same(folder, &shown.identity);
        is_same.then(|| {
            let facts = self.read(folder);
            FolderEntry::describe_folder(name, folder, facts, Some(&shown))
        })
    }

    fn is_on_another_disk(&self, path: &Path, mounts: &Mounts) -> bool {
        let root = self.find_path(self.root());
        let mut inside_the_root = path.ancestors().take_while(|folder| *folder != root);
        inside_the_root.any(|folder| mounts.is_mount_point(folder))
    }
}

impl ListedEntries {
    fn fail(folder: FolderId, problem: String) -> Self {
        Self {
            folder,
            entries: Vec::new(),
            mount_points: Vec::new(),
            is_replaced: false,
            problem: Some(problem),
        }
    }

    fn read(&mut self, folder: &Folder, mounts: &Mounts) -> io::Result<()> {
        list_folder(folder, mounts, &mut |listed| match listed {
            Listed::Entry(entry) => self.entries.push(entry),
            Listed::MountPoint(name) => {
                let is_remote = mounts.is_known_as_remote(&folder.path.join(&name));
                self.mount_points.push(MountPoint { name, is_remote });
            }
            Listed::Unreadable(_) => self.problem = Some(PARTLY_LISTED.into()),
        })
    }

    pub fn join(&self, tree: &Tree) -> OpenedFolder {
        let (folders, others): (Vec<&DirEntryMeta>, Vec<&DirEntryMeta>) = self
            .entries
            .iter()
            .partition(|entry| entry.meta.kind == Kind::Dir);
        let mut found: HashMap<&OsStr, &Meta> = folders
            .into_iter()
            .map(|entry| (entry.name.as_os_str(), &entry.meta))
            .collect();
        let mut entries = Vec::with_capacity(self.entries.len());
        for id in self.list_walked_subfolders(tree) {
            let Some(name) = tree.find_name(id) else {
                continue;
            };
            let shown = found.get(name).copied();
            let is_same = shown.is_some_and(|shown| tree.is_same(id, &shown.identity));
            let is_unsure = shown.is_none() && self.problem.is_some();
            if is_same || (is_unsure && !self.holds_mount_point(name)) {
                found.remove(name);
                let facts = tree.read(id);
                entries.push(FolderEntry::describe_folder(name, id, facts, shown));
            }
        }
        let mount_points = self.mount_points.iter();
        entries.extend(mount_points.map(|mount_point| {
            FolderEntry::describe_mount_point(&mount_point.name, mount_point.is_remote)
        }));
        let others = others.into_iter();
        let others = others.map(|entry| (entry.name.as_os_str(), &entry.meta));
        let alone = found.into_iter().chain(others);
        entries.extend(alone.map(|(name, shown)| FolderEntry::describe_alone(name, shown)));
        OpenedFolder {
            path: tree.find_path(self.folder),
            facts: self.read_facts(tree),
            entries,
            problem: self.problem.clone(),
        }
    }

    fn list_walked_subfolders(&self, tree: &Tree) -> Vec<FolderId> {
        if self.is_replaced {
            return Vec::new();
        }
        tree.list_subfolders(self.folder)
    }

    fn holds_mount_point(&self, name: &OsStr) -> bool {
        let mut mount_points = self.mount_points.iter();
        mount_points.any(|mount_point| mount_point.name == name)
    }

    fn read_facts(&self, tree: &Tree) -> FolderFacts {
        if self.is_replaced {
            return FolderFacts {
                size: Size::Unknown,
                files: 0,
                newest: None,
                state: FolderState::Unreadable,
                holds_shared_files: false,
                imprint: 0,
            };
        }
        tree.read(self.folder)
    }
}
