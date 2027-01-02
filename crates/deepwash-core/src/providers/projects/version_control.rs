use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use super::open_cache::{BARE_REPOSITORY_FILE, BARE_REPOSITORY_FOLDERS};
use crate::exec::REPOSITORY_MARK;
use crate::platform::{DirEntryMeta, Kind, Mounts, metadata};
use crate::providers::remote_way::leads_to_a_remote_mount;

const GIT: &str = "Git";
const JUJUTSU: &str = ".jj";

struct Mark {
    name: &'static str,
    system: &'static str,
    files_that_prove_it: &'static [&'static str],
    holds_history: bool,
}

const fn repository(name: &'static str, system: &'static str) -> Mark {
    Mark {
        name,
        system,
        files_that_prove_it: &[],
        holds_history: true,
    }
}

const fn settings(name: &'static str, system: &'static str) -> Mark {
    Mark {
        holds_history: false,
        ..repository(name, system)
    }
}

const MARKS: [Mark; 14] = [
    repository(".svn", "Subversion"),
    repository(".hg", "Mercurial"),
    repository(JUJUTSU, "Jujutsu"),
    repository(".sl", "Sapling"),
    repository(".bzr", "Bazaar"),
    repository("_darcs", "Darcs"),
    repository(".fslckout", "Fossil"),
    repository("_FOSSIL_", "Fossil"),
    repository("$tf", "Team Foundation"),
    repository("$TF", "Team Foundation"),
    repository(".plastic", "Plastic SCM"),
    settings(".p4config.txt", "Perforce"),
    settings(".p4config", "Perforce"),
    Mark {
        files_that_prove_it: &["Entries", "Root"],
        ..settings("CVS", "CVS")
    },
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorkingCopy {
    pub folder: Arc<Path>,
    pub system: &'static str,
}

pub fn is_repository(listing: &[DirEntryMeta]) -> bool {
    listing.iter().any(|entry| entry.name == REPOSITORY_MARK)
}

pub fn find_working_copy(folder: &Path, listing: &[DirEntryMeta]) -> Option<WorkingCopy> {
    let holds = |mark: &str| listing.iter().any(|entry| entry.name == mark);
    let may_be_elsewhere = |mark: &str| {
        let mut entries = listing.iter().filter(|entry| entry.name == mark);
        entries.any(|entry| entry.meta.kind == Kind::Symlink || !entry.meta.was_asked())
    };
    find_mark(folder, holds, |mark, file| {
        may_be_elsewhere(mark) || exists(&folder.join(mark).join(file))
    })
}

pub fn find_working_copy_above(start: &Path, mounts: &Mounts) -> Option<WorkingCopy> {
    let is_there = |path: &Path| is_mounted_or_exists(path, start, mounts);
    for folder in start.ancestors() {
        let holds = |mark: &str| is_there(&folder.join(mark));
        let found = find_mark(folder, holds, |mark, file| {
            let file = folder.join(mark).join(file);
            leads_to_a_remote_mount(&file, start, mounts) || is_there(&file)
        });
        if found.is_some() || holds(REPOSITORY_MARK) {
            return found;
        }
    }
    None
}

pub fn find_repository(start: &Path, mounts: &Mounts) -> Option<PathBuf> {
    let mut folders = start.ancestors();
    let holds_mark =
        |folder: &&Path| is_mounted_or_exists(&folder.join(REPOSITORY_MARK), start, mounts);
    folders.find(holds_mark).map(Path::to_path_buf)
}

pub fn find_bare_repository(start: &Path, mounts: &Mounts) -> Option<PathBuf> {
    let is_there = |path: &Path| is_mounted_or_exists(path, start, mounts);
    let is_bare = |folder: &&Path| {
        let mut names = BARE_REPOSITORY_FOLDERS
            .iter()
            .chain([&BARE_REPOSITORY_FILE]);
        names.all(|name| is_there(&folder.join(name)))
    };
    start.ancestors().find(is_bare).map(Path::to_path_buf)
}

pub fn name_system_with_history(name: &OsStr) -> Option<&'static str> {
    if name == REPOSITORY_MARK {
        return Some(GIT);
    }
    let mut marks = MARKS.iter().filter(|mark| mark.holds_history);
    marks.find(|mark| name == mark.name).map(|mark| mark.system)
}

fn find_mark(
    folder: &Path,
    holds: impl Fn(&str) -> bool,
    holds_inside: impl Fn(&str, &str) -> bool,
) -> Option<WorkingCopy> {
    let is_proven = |mark: &Mark| {
        let mut files = mark.files_that_prove_it.iter();
        files.len() == 0 || files.any(|file| holds_inside(mark.name, file))
    };
    let is_used_beside_git = |mark: &Mark| mark.name == JUJUTSU && holds(REPOSITORY_MARK);
    let mut marks = MARKS.iter().filter(|mark| holds(mark.name));
    let mark = marks.find(|mark| is_proven(mark) && !is_used_beside_git(mark))?;
    Some(WorkingCopy {
        folder: folder.into(),
        system: mark.system,
    })
}

fn is_mounted_or_exists(path: &Path, start: &Path, mounts: &Mounts) -> bool {
    mounts.is_mount_point(path) || mounts.find_remote_around(path, start).is_some() || exists(path)
}

fn exists(path: &Path) -> bool {
    metadata(path).is_ok()
}
