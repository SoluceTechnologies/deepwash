use std::collections::HashSet;
use std::ffi::OsStr;
use std::io;
use std::path::{Path, PathBuf};

use crate::platform::{
    DirEntryMeta, Dirs, Kind, Mounts, locate_download_folders, normalize_for_comparison,
    resolve_path,
};
use crate::providers::projects::{
    find_unread_project_file, find_working_copy, is_project, is_repository, list_folder,
};
use crate::providers::remote_way::leads_to_a_remote_mount;
use crate::safety::resolve_existing_part;
use crate::sanitize::escape_text;

const ON_A_SERVER: &str = "it is on a network, or given by another program, so it may never answer";

pub struct Place {
    pub root: PathBuf,
    pub folder: PathBuf,
    pub entry: DirEntryMeta,
}

#[derive(Default)]
pub struct Search {
    pub files: Vec<Place>,
    pub left_out: Vec<String>,
    pub mounted: Vec<String>,
    pub unreadable: Vec<PathBuf>,
}

pub fn list_download_folders(dirs: &Dirs) -> Vec<PathBuf> {
    locate_download_folders(dirs)
}

impl Search {
    pub fn run(folders: &[PathBuf], home: &Path, mounts: &Mounts, only: Option<&Path>) -> Self {
        let mut search = Self::default();
        let home = resolve_existing_part(home);
        for folder in folders {
            if leads_to_a_remote_mount(folder, &home, mounts) {
                search.left_out.push(say_left_out(folder, ON_A_SERVER));
                continue;
            }
            let root = match resolve_path(folder) {
                Ok(root) => root,
                Err(error) if error.kind() == io::ErrorKind::NotFound => continue,
                Err(_) => {
                    search.unreadable.push(folder.clone());
                    continue;
                }
            };
            if let Some(reason) = explain_why_it_is_left_out(&root, &home, mounts) {
                search.left_out.push(say_left_out(&root, &reason));
                continue;
            }
            search.look_into_root(&root, mounts, only);
        }
        let mut known = HashSet::new();
        search
            .files
            .retain(|place| known.insert(normalize_for_comparison(&place.find_path())));
        search
    }

    fn look_into_root(&mut self, root: &Path, mounts: &Mounts, only: Option<&Path>) {
        let Some(entries) = self.list(root, mounts) else {
            return;
        };
        if let Some(reason) = name_the_repository(root, &entries) {
            self.left_out.push(say_left_out(root, &reason));
            return;
        }
        let may_be_a_folder =
            |entry: &&DirEntryMeta| entry.meta.kind == Kind::Dir || !entry.meta.was_asked();
        let subfolders = entries.iter().filter(may_be_a_folder);
        let subfolders = subfolders.filter(|entry| !is_hidden(&entry.name));
        for folder in subfolders.map(|entry| root.join(&entry.name)) {
            if only.is_some_and(|only| !only.starts_with(&folder)) {
                continue;
            }
            if mounts.is_mount_point(&folder) {
                self.mounted.push(escape_text(folder.as_os_str()));
                continue;
            }
            let Some(entries) = self.list(&folder, mounts) else {
                continue;
            };
            if name_what_works_here(&folder, &entries).is_none() {
                self.add_files(root, &folder, entries);
            }
        }
        self.add_files(root, root, entries);
    }

    fn list(&mut self, folder: &Path, mounts: &Mounts) -> Option<Vec<DirEntryMeta>> {
        match list_folder(folder, mounts) {
            Ok(entries) => Some(entries),
            Err(error) if error.kind() == io::ErrorKind::NotFound => None,
            Err(_) => {
                self.unreadable.push(folder.to_path_buf());
                None
            }
        }
    }

    fn add_files(&mut self, root: &Path, folder: &Path, entries: Vec<DirEntryMeta>) {
        let files = entries.into_iter();
        let files = files.filter(|entry| entry.meta.kind == Kind::File);
        self.files.extend(files.map(|entry| Place {
            root: root.to_path_buf(),
            folder: folder.to_path_buf(),
            entry,
        }));
    }
}

impl Place {
    pub fn find_path(&self) -> PathBuf {
        self.folder.join(&self.entry.name)
    }
}

fn explain_why_it_is_left_out(root: &Path, home: &Path, mounts: &Mounts) -> Option<String> {
    let (folder, home) = (
        normalize_for_comparison(root),
        normalize_for_comparison(home),
    );
    if home.starts_with(&folder) {
        return Some("it is your home folder, or holds it".into());
    }
    let below_the_home = folder.strip_prefix(&home);
    if below_the_home.is_ok_and(|names| names.iter().any(is_hidden)) {
        return Some("it is in a hidden folder".into());
    }
    let above = root.ancestors().skip(1);
    let mut above = above.take_while(|folder| !home.starts_with(normalize_for_comparison(folder)));
    above.find_map(|folder| match list_folder(folder, mounts) {
        Ok(entries) => name_what_works_here(folder, &entries),
        Err(error) => Some(format!(
            "'{}', which holds it, cannot be read: {error}",
            escape_text(folder.as_os_str())
        )),
    })
}

fn name_what_works_here(folder: &Path, entries: &[DirEntryMeta]) -> Option<String> {
    name_the_repository(folder, entries).or_else(|| {
        let shown = escape_text(folder.as_os_str());
        let is_one = is_project(entries) || find_unread_project_file(entries).is_some();
        is_one.then(|| format!("'{shown}' holds the file of a project"))
    })
}

fn name_the_repository(folder: &Path, entries: &[DirEntryMeta]) -> Option<String> {
    let is_one = is_repository(entries) || find_working_copy(folder, entries).is_some();
    is_one.then(|| format!("'{}' is a repository", escape_text(folder.as_os_str())))
}

fn say_left_out(root: &Path, reason: &str) -> String {
    format!(
        "'{}' is not searched for installers: {reason}.",
        escape_text(root.as_os_str())
    )
}

fn is_hidden(name: &OsStr) -> bool {
    name.as_encoded_bytes().starts_with(b".")
}
