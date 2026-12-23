use std::collections::HashSet;
use std::fs::File;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock};

use super::candidate::Candidate;
use super::file_names::{FileName, list_matching};
use super::lock_formats::choose_member_reader;
use super::project_files::{NODE_LOCKS, PYTHON_LOCKS};
use crate::platform::{DirEntryMeta, metadata};

const LARGEST_LOCK_FILE: u64 = 16 * 1024 * 1024;

#[derive(Debug, Clone, Copy)]
pub enum Ecosystem {
    Node,
    Python,
}

#[derive(Debug, Clone, Default)]
pub struct Workspaces {
    node: Option<Arc<Workspace>>,
    python: Option<Arc<Workspace>>,
}

#[derive(Debug)]
struct Workspace {
    folder: Arc<Path>,
    lock_files: Vec<PathBuf>,
    members: OnceLock<HashSet<String>>,
}

impl Workspaces {
    pub fn enter(&mut self, folder: &Path, listing: &[DirEntryMeta]) {
        if let Some(workspace) = Workspace::find_at(folder, listing, NODE_LOCKS) {
            self.node = Some(workspace);
        }
        if let Some(workspace) = Workspace::find_at(folder, listing, PYTHON_LOCKS) {
            self.python = Some(workspace);
        }
    }

    pub fn find_around(&self, candidate: &Candidate) -> Option<Arc<Path>> {
        let workspace = match candidate.rule.workspace? {
            Ecosystem::Node if holds_install_record(candidate) => None,
            Ecosystem::Node => self.node.as_ref(),
            Ecosystem::Python => self.python.as_ref(),
        }?;
        let package = candidate.path.parent()?;
        workspace
            .has_member(package)
            .then(|| Arc::clone(&workspace.folder))
    }
}

impl Workspace {
    fn find_at(folder: &Path, listing: &[DirEntryMeta], locks: &[FileName]) -> Option<Arc<Self>> {
        let lock_files: Vec<PathBuf> = list_matching(listing, locks)
            .map(|entry| folder.join(&entry.name))
            .collect();
        (!lock_files.is_empty()).then(|| {
            Arc::new(Self {
                folder: folder.into(),
                lock_files,
                members: OnceLock::new(),
            })
        })
    }

    fn has_member(&self, package: &Path) -> bool {
        let Some(place) = write_as_in_lock_files(package, &self.folder) else {
            return false;
        };
        let members = self
            .members
            .get_or_init(|| read_common_members(&self.lock_files));
        members.contains(&place)
    }
}

fn write_as_in_lock_files(package: &Path, workspace: &Path) -> Option<String> {
    let inside = package.strip_prefix(workspace).ok()?;
    let steps: Option<Vec<&str>> = inside.iter().map(|step| step.to_str()).collect();
    Some(steps?.join("/"))
}

fn read_common_members(lock_files: &[PathBuf]) -> HashSet<String> {
    lock_files
        .iter()
        .map(|lock_file| read_members(lock_file).unwrap_or_default())
        .reduce(|members, others| &members & &others)
        .unwrap_or_default()
}

fn read_members(lock_file: &Path) -> Option<HashSet<String>> {
    let read = choose_member_reader(lock_file.file_name()?.to_str()?)?;
    let mut text = String::new();
    let file = File::open(lock_file).ok()?;
    let length = file
        .take(LARGEST_LOCK_FILE + 1)
        .read_to_string(&mut text)
        .ok()?;
    (length as u64 <= LARGEST_LOCK_FILE).then(|| read(&text))?
}

fn holds_install_record(candidate: &Candidate) -> bool {
    let mut records = candidate.rule.install_records.iter();
    records.any(|record| metadata(&candidate.path.join(record)).is_ok())
}
