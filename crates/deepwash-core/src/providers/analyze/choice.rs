use std::path::{Path, PathBuf};
use std::time::SystemTime;

use crate::model::{Item, Method, Plan, Risk, Size, State, Target, Tool, Weight, WhyNotTicked};
use crate::platform::{Kind, Meta};
use crate::sanitize::{clean_text, escape_text};
use crate::scan::{EntryKind, FolderEntry, FolderState};
use crate::units::group_digits;

const NOT_LOOKED_AT: &str = "It could not be looked at just now";
const CHOSEN_BY_HAND: &str = "you chose it yourself";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Marked {
    pub path: PathBuf,
    pub shown: Meta,
    pub size: Size,
    pub files: u64,
    pub newest: Option<SystemTime>,
    pub holds_shared_files: bool,
    pub imprint: u64,
}

impl Marked {
    pub fn describe(path: &Path, entry: &FolderEntry) -> Result<Self, &'static str> {
        if let Some(objection) = find_gap(entry.kind) {
            return Err(objection);
        }
        Ok(Self {
            path: path.to_path_buf(),
            shown: entry.shown.clone().ok_or(NOT_LOOKED_AT)?,
            size: entry.size,
            files: entry.files,
            newest: entry.newest,
            holds_shared_files: entry.holds_shared_files,
            imprint: entry.imprint,
        })
    }

    pub fn is_unchanged(&self, latest: &Self) -> bool {
        let is_folder = self.shown.kind == Kind::Dir;
        let may_count_elsewhere =
            is_folder && (self.holds_shared_files || latest.holds_shared_files);
        let read = |mark: &Self| {
            (
                mark.shown.identity,
                mark.shown.kind,
                mark.shown.modified,
                mark.files,
                mark.newest,
                mark.imprint,
                (!is_folder).then(|| (mark.shown.len, mark.shown.find_own_status_change())),
                (!may_count_elsewhere).then_some(mark.size),
            )
        };
        read(self) == read(latest)
    }

    pub(super) fn has_arrived_unchanged(&self, arrived: &Self) -> bool {
        let is_folder = self.shown.kind == Kind::Dir;
        let read = |mark: &Self| {
            (
                mark.shown.identity,
                mark.files,
                mark.newest,
                mark.imprint,
                (!is_folder).then_some((mark.shown.len, mark.shown.modified)),
            )
        };
        read(self) == read(arrived)
    }
}

fn find_gap(kind: EntryKind) -> Option<&'static str> {
    match kind {
        EntryKind::Folder(FolderState::Read) | EntryKind::File | EntryKind::Link => None,
        EntryKind::Folder(FolderState::Walking) => {
            Some("It is still being read, so its size grows")
        }
        EntryKind::Folder(FolderState::PartlyRead) => {
            Some("A part of it could not be read, so it takes at least this much")
        }
        EntryKind::Folder(FolderState::Unreadable) => {
            Some("Your account cannot read this folder, so nobody knows what it holds")
        }
        EntryKind::Folder(FolderState::MountPoint { is_remote: false }) => {
            Some("Another disk is mounted here, so it is not part of this total")
        }
        EntryKind::Folder(FolderState::MountPoint { is_remote: true }) => Some(
            "A network folder is mounted here, so it is not part of this total and was not asked for anything",
        ),
        EntryKind::FolderNotWalked => Some(
            "This folder was made, or took the place of another one, after the folders were read, so its size is not known",
        ),
        EntryKind::Special => {
            Some("This is not an ordinary file, but a pipe, a socket or a device")
        }
    }
}

pub fn plan_removal(root: &Path, marked: &[Marked]) -> Plan {
    Plan {
        items: marked.iter().map(|mark| describe(root, mark)).collect(),
        ..Plan::default()
    }
}

fn describe(root: &Path, mark: &Marked) -> Item {
    let path = &mark.path;
    let inside_the_root = path.strip_prefix(root).unwrap_or(path);
    Item {
        id: escape_text(path.as_os_str()),
        tool: Tool::Analyze,
        group: escape_text(root.as_os_str()),
        label: clean_text(inside_the_root.as_os_str()),
        details: list_details(mark),
        reasons_not_ticked: vec![WhyNotTicked::new(CHOSEN_BY_HAND, Weight::Decided)],
        target: Target::Path {
            path: path.clone(),
            root: root.to_path_buf(),
            identity: mark.shown.identity,
            method: Method::Trash,
        },
        size: mark.size,
        risk: Risk::Data,
        preselected: false,
        state: find_objection(root, path).map_or(State::Available, |objection| {
            State::Skipped(objection.into())
        }),
        last_used: mark.newest,
        blocked_by: Vec::new(),
        stops_first: Vec::new(),
    }
}

fn list_details(mark: &Marked) -> Vec<(String, String)> {
    let files = (mark.shown.kind == Kind::Dir).then(|| ("Files".into(), group_digits(mark.files)));
    let kind = ("Kind".into(), name_kind(mark.shown.kind).into());
    [kind].into_iter().chain(files).collect()
}

fn find_objection(root: &Path, path: &Path) -> Option<&'static str> {
    if path == root {
        Some("it is the folder that you analyse. Choose what is inside it")
    } else if !path.starts_with(root) {
        Some("it is outside the folder that you analyse. Analyse a folder that holds it")
    } else {
        None
    }
}

fn name_kind(kind: Kind) -> &'static str {
    match kind {
        Kind::Dir => "folder",
        Kind::File => "file",
        Kind::Symlink => "link",
        Kind::Other => "special file",
    }
}
