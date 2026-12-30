use std::ffi::OsStr;
use std::fs;
use std::path::Path;
use std::sync::Arc;

use crate::exec::REPOSITORY_MARK;
use crate::platform::DirEntryMeta;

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
    find_mark(folder, holds)
}

pub fn find_working_copy_above(folder: &Path) -> Option<WorkingCopy> {
    for folder in folder.ancestors() {
        let holds = |mark: &str| exists(&folder.join(mark));
        let found = find_mark(folder, holds);
        if found.is_some() || holds(REPOSITORY_MARK) {
            return found;
        }
    }
    None
}

pub fn name_system_with_history(name: &OsStr) -> Option<&'static str> {
    if name == REPOSITORY_MARK {
        return Some(GIT);
    }
    let mut marks = MARKS.iter().filter(|mark| mark.holds_history);
    marks.find(|mark| name == mark.name).map(|mark| mark.system)
}

fn find_mark(folder: &Path, holds: impl Fn(&str) -> bool) -> Option<WorkingCopy> {
    let is_proven = |mark: &Mark| {
        let mut files = mark.files_that_prove_it.iter();
        files.len() == 0 || files.any(|file| exists(&folder.join(mark.name).join(file)))
    };
    let is_used_beside_git = |mark: &Mark| mark.name == JUJUTSU && holds(REPOSITORY_MARK);
    let mut marks = MARKS.iter().filter(|mark| holds(mark.name));
    let mark = marks.find(|mark| is_proven(mark) && !is_used_beside_git(mark))?;
    Some(WorkingCopy {
        folder: folder.into(),
        system: mark.system,
    })
}

fn exists(path: &Path) -> bool {
    fs::symlink_metadata(path).is_ok()
}
