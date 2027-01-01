use std::path::Path;

use deepwash_core::model::Size;
use deepwash_core::sanitize::{clean_text, escape_text};
use deepwash_core::scan::{BigFile, EntryKind, FolderState};
use serde::Serialize;

use super::document::Document;
use super::entries::{SizeEntry, count_seconds};
use crate::commands::{AnalysedEntry, AnalysedFolder, Analysis};

#[derive(Debug, Serialize)]
pub struct AnalysisEntry {
    pub root: Option<String>,
    pub complete: bool,
    pub tree: FolderNode,
    pub largest: Vec<FileNode>,
    pub old: Vec<FileNode>,
}

#[derive(Debug, Serialize)]
pub struct FolderNode {
    #[serde(flatten)]
    pub place: PlaceEntry,
    pub state: &'static str,
    pub size: SizeEntry,
    pub files: Option<u64>,
    pub newest: Option<i64>,
    pub holds_shared_files: bool,
    pub folders: Option<Vec<FolderNode>>,
    pub files_listed: Option<Vec<FileNode>>,
}

#[derive(Debug, Serialize)]
pub struct FileNode {
    #[serde(flatten)]
    pub place: PlaceEntry,
    pub kind: &'static str,
    pub size: SizeEntry,
    pub newest: Option<i64>,
}

#[derive(Debug, Serialize)]
pub struct PlaceEntry {
    pub id: String,
    pub path: Option<String>,
}

pub fn describe_analysis_as_document(analysis: &Analysis) -> Document {
    let folder = &analysis.folder;
    let mut notes = Vec::new();
    note_problems(folder, &mut notes);
    let list = |files: &[BigFile]| files.iter().map(describe_big_file).collect();
    Document {
        cancelled: analysis.is_cancelled,
        notes,
        analysis: Some(AnalysisEntry {
            root: folder.path.to_str().map(str::to_string),
            complete: analysis.explored.is_complete,
            tree: describe_root(folder),
            largest: list(&analysis.explored.largest),
            old: list(&analysis.explored.oldest),
        }),
        ..Document::new(Some("analyze"))
    }
}

fn note_problems(folder: &AnalysedFolder, notes: &mut Vec<String>) {
    if let Some(problem) = &folder.problem {
        let path = clean_text(folder.path.as_os_str());
        notes.push(format!("'{path}' could not be listed whole: {problem}"));
    }
    let inside = folder.entries.iter();
    for folder in inside.filter_map(|entry| entry.inside.as_ref()) {
        note_problems(folder, notes);
    }
}

fn describe_root(folder: &AnalysedFolder) -> FolderNode {
    FolderNode {
        place: describe_place(&folder.path),
        state: name_state(folder.facts.state),
        size: folder.facts.size.into(),
        files: Some(folder.facts.files),
        newest: folder.facts.newest.map(count_seconds),
        holds_shared_files: folder.facts.holds_shared_files,
        folders: Some(list_folders(folder)),
        files_listed: Some(list_files(folder)),
    }
}

fn list_folders(folder: &AnalysedFolder) -> Vec<FolderNode> {
    let describe = |AnalysedEntry { entry, inside }: &AnalysedEntry| {
        let state = match entry.kind {
            EntryKind::Folder(state) => name_state(state),
            EntryKind::FolderNotWalked => "not_read",
            EntryKind::File | EntryKind::Link | EntryKind::Special => return None,
        };
        Some(FolderNode {
            place: describe_place(&folder.path.join(&entry.name)),
            state,
            size: entry.size.into(),
            files: (entry.size != Size::Unknown).then_some(entry.files),
            newest: entry.newest.map(count_seconds),
            holds_shared_files: entry.holds_shared_files,
            folders: inside.as_ref().map(list_folders),
            files_listed: inside.as_ref().map(list_files),
        })
    };
    folder.entries.iter().filter_map(describe).collect()
}

fn list_files(folder: &AnalysedFolder) -> Vec<FileNode> {
    let describe = |AnalysedEntry { entry, .. }: &AnalysedEntry| {
        let kind = match entry.kind {
            EntryKind::Folder(_) | EntryKind::FolderNotWalked => return None,
            EntryKind::File => "file",
            EntryKind::Link => "link",
            EntryKind::Special => "special",
        };
        Some(FileNode {
            place: describe_place(&folder.path.join(&entry.name)),
            kind,
            size: entry.size.into(),
            newest: entry.newest.map(count_seconds),
        })
    };
    folder.entries.iter().filter_map(describe).collect()
}

fn describe_big_file(file: &BigFile) -> FileNode {
    FileNode {
        place: describe_place(&file.path),
        kind: "file",
        size: Size::Exact(file.size).into(),
        newest: Some(count_seconds(file.shown.modified)),
    }
}

fn describe_place(path: &Path) -> PlaceEntry {
    PlaceEntry {
        id: escape_text(path.as_os_str()),
        path: path.to_str().map(str::to_string),
    }
}

fn name_state(state: FolderState) -> &'static str {
    match state {
        FolderState::Walking => "walking",
        FolderState::Read => "read",
        FolderState::PartlyRead => "partly_read",
        FolderState::Unreadable => "unreadable",
        FolderState::MountPoint { is_remote: false } => "mounted",
        FolderState::MountPoint { is_remote: true } => "network",
    }
}
