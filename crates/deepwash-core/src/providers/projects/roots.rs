use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc::Sender;

use super::folder_listing::list_folder;
use super::installed_software::{
    is_inside_installed_software, is_installed_software, may_hold_projects,
};
use super::place::{Batch, OpenRepository, Place};
use super::project_files::is_project;
use crate::exec::find_repository;
use crate::model::ScanEvent;
use crate::platform::{DirEntryMeta, Dirs, Kind, metadata, resolve_path};
use crate::sanitize::escape_text;

const USUAL_NAMES: [&str; 14] = [
    "www",
    "dev",
    "Projects",
    "Code",
    "GitHub",
    "Workspace",
    "Repos",
    "Development",
    "Developer",
    "src",
    "IdeaProjects",
    "RustroverProjects",
    "PycharmProjects",
    "WebstormProjects",
];

pub fn default_roots(dirs: &Dirs) -> Vec<PathBuf> {
    let home = &dirs.home;
    let mut roots: Vec<PathBuf> = list_folder(home)
        .unwrap_or_default()
        .iter()
        .filter(|entry| !is_installed_software(home, home, &entry.name))
        .filter(|entry| may_hold_projects(&entry.name))
        .filter(|entry| {
            let folder = home.join(&entry.name);
            match entry.meta.kind {
                Kind::Dir => has_usual_name(entry) || holds_a_project(home, &folder),
                Kind::Symlink => has_usual_name(entry) && fs::metadata(folder).is_ok_and(is_folder),
                Kind::File | Kind::Other => false,
            }
        })
        .map(|entry| home.join(&entry.name))
        .collect();
    roots.sort();
    roots
}

pub fn prepare_roots(
    roots: &[PathBuf],
    home: &Path,
    batches: &Sender<Batch>,
    events: &Sender<ScanEvent>,
) -> Vec<(PathBuf, Place)> {
    let mut repositories: HashMap<PathBuf, Arc<OpenRepository>> = HashMap::new();
    let mut starts = Vec::new();
    for root in roots {
        let shown = escape_text(root.as_os_str());
        let Some(real_root) = resolve_folder(root) else {
            let text =
                format!("'{shown}' is not a folder that can be read, so it was not scanned.");
            let _ = events.send(ScanEvent::Missed(text));
            continue;
        };
        if is_inside_installed_software(home, &real_root) {
            let text = format!("'{shown}' belongs to installed software, so it was not scanned.");
            let _ = events.send(ScanEvent::Note(text));
            continue;
        }
        let repository = find_repository(&real_root).map(|folder| {
            let open = || OpenRepository::new(folder.clone(), batches.clone());
            Arc::clone(repositories.entry(folder.clone()).or_insert_with(open))
        });
        let is_repository_of_the_home = repository
            .as_ref()
            .is_some_and(|repository| repository.holds(home));
        let mut place = Place::start(&real_root, repository, batches.clone());
        if is_repository_of_the_home {
            place.open_project = None;
        }
        starts.push((real_root, place));
    }
    starts
}

fn resolve_folder(root: &Path) -> Option<PathBuf> {
    let real_root = resolve_path(root).ok()?;
    let kind = metadata(&real_root).ok()?.kind;
    (kind == Kind::Dir).then_some(real_root)
}

fn holds_a_project(home: &Path, folder: &Path) -> bool {
    let listing = list_folder(folder).unwrap_or_default();
    is_project(&listing)
        || listing
            .iter()
            .filter(|entry| entry.meta.kind == Kind::Dir)
            .filter(|entry| !is_installed_software(home, folder, &entry.name))
            .filter(|entry| may_hold_projects(&entry.name))
            .filter_map(|entry| list_folder(&folder.join(&entry.name)).ok())
            .any(|listing| is_project(&listing))
}

fn has_usual_name(entry: &DirEntryMeta) -> bool {
    let mut usual_names = USUAL_NAMES.iter();
    usual_names.any(|name| entry.name.eq_ignore_ascii_case(name))
}

fn is_folder(found: fs::Metadata) -> bool {
    found.is_dir()
}
