use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use super::folder_listing::list_folder;
use super::installed_software::{is_installed_software, may_hold_projects};
use super::project_files::is_project;
use crate::platform::{DirEntryMeta, Dirs, Kind, Mounts, metadata, resolve_path};
use crate::providers::remote_way::find_remote_on_the_way;
use crate::scan::Walker;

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

#[derive(Debug, Default, PartialEq, Eq)]
pub struct DefaultRoots {
    pub folders: Vec<PathBuf>,
    pub mounts_left_out: Vec<PathBuf>,
}

pub fn find_default_roots(dirs: &Dirs, walker: &Walker) -> DefaultRoots {
    let mut search = Search {
        home: &dirs.home,
        mounts: walker.mounts(),
        mounts_left_out: Vec::new(),
    };
    let mut folders = Vec::new();
    for entry in search.list_where_projects_may_be(&dirs.home) {
        let folder = dirs.home.join(&entry.name);
        let is_root = match entry.meta.kind {
            Kind::Dir => has_usual_name(&entry) || search.holds_a_project(&folder),
            Kind::Symlink => has_usual_name(&entry) && search.leads_to_a_folder(&folder),
            Kind::File | Kind::Other => false,
        };
        if is_root {
            folders.push(folder);
        }
    }
    folders.sort();
    search.mounts_left_out.sort();
    DefaultRoots {
        folders,
        mounts_left_out: search.mounts_left_out,
    }
}

struct Search<'a> {
    home: &'a Path,
    mounts: &'a Mounts,
    mounts_left_out: Vec<PathBuf>,
}

impl Search<'_> {
    fn list_where_projects_may_be(&mut self, folder: &Path) -> Vec<DirEntryMeta> {
        let listing = list_folder(folder, self.mounts).unwrap_or_default();
        let may_hold_projects = |entry: &DirEntryMeta| {
            !is_installed_software(self.home, folder, &entry.name) && may_hold_projects(&entry.name)
        };
        let entries: Vec<DirEntryMeta> = listing.into_iter().filter(may_hold_projects).collect();
        let entries = entries.into_iter();
        entries
            .filter_map(|entry| self.ask_unless_remote(folder, entry))
            .collect()
    }

    fn ask_unless_remote(&mut self, folder: &Path, entry: DirEntryMeta) -> Option<DirEntryMeta> {
        if entry.meta.was_asked() {
            return Some(entry);
        }
        let place = folder.join(&entry.name);
        if self.mounts.find_remote_around(&place, self.home).is_some() {
            self.mounts_left_out.push(place);
            return None;
        }
        let meta = metadata(&place).ok()?;
        Some(DirEntryMeta { meta, ..entry })
    }

    fn holds_a_project(&mut self, folder: &Path) -> bool {
        let is_a_project_folder =
            |folder: &Path| list_folder(folder, self.mounts).is_ok_and(|found| is_project(&found));
        if is_a_project_folder(folder) {
            return true;
        }
        let subfolders = self.list_where_projects_may_be(folder).into_iter();
        let mut subfolders = subfolders.filter(|entry| entry.meta.kind == Kind::Dir);
        subfolders.any(|entry| {
            list_folder(&folder.join(&entry.name), self.mounts)
                .is_ok_and(|found| is_project(&found))
        })
    }

    fn leads_to_a_folder(&mut self, link: &Path) -> bool {
        if find_remote_on_the_way(link, self.home, self.mounts, &read_link_on_disk).is_some() {
            self.mounts_left_out.push(link.to_path_buf());
            return false;
        }
        let target = resolve_path(link).and_then(|target| metadata(&target));
        target.is_ok_and(|target| target.kind == Kind::Dir)
    }
}

fn read_link_on_disk(path: &Path) -> io::Result<Option<PathBuf>> {
    match metadata(path)?.kind {
        Kind::Symlink => fs::read_link(path).map(Some),
        Kind::File | Kind::Dir | Kind::Other => Ok(None),
    }
}

fn has_usual_name(entry: &DirEntryMeta) -> bool {
    let mut usual_names = USUAL_NAMES.iter();
    usual_names.any(|name| entry.name.eq_ignore_ascii_case(name))
}
