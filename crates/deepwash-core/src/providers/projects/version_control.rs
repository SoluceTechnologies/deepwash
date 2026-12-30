use std::ffi::OsStr;
use std::fs;
use std::path::Path;

use crate::platform::DirEntryMeta;

pub const REPOSITORY_MARK: &str = ".git";

const GIT: &str = "Git";
const JUJUTSU: &str = "Jujutsu";
const NAMES_WITHOUT_HISTORY: &str = "CVS";

const OTHER_SYSTEMS: [(&str, &str); 8] = [
    (".svn", "Subversion"),
    (".hg", "Mercurial"),
    (".jj", JUJUTSU),
    (".bzr", "Bazaar"),
    ("_darcs", "Darcs"),
    ("CVS", NAMES_WITHOUT_HISTORY),
    (".fslckout", "Fossil"),
    ("_FOSSIL_", "Fossil"),
];

pub fn is_repository(listing: &[DirEntryMeta]) -> bool {
    listing.iter().any(|entry| entry.name == REPOSITORY_MARK)
}

pub fn find_other_system(listing: &[DirEntryMeta]) -> Option<&'static str> {
    find_other_system_among(|mark| listing.iter().any(|entry| entry.name == mark))
}

pub fn find_other_system_above(folder: &Path) -> Option<&'static str> {
    for folder in folder.ancestors() {
        let holds = |mark: &str| fs::symlink_metadata(folder.join(mark)).is_ok();
        let system = find_other_system_among(holds);
        if system.is_some() || holds(REPOSITORY_MARK) {
            return system;
        }
    }
    None
}

pub fn name_system_with_history(name: &OsStr) -> Option<&'static str> {
    if name == REPOSITORY_MARK {
        return Some(GIT);
    }
    let mut systems = OTHER_SYSTEMS.iter();
    let (_, system) = systems.find(|(mark, _)| name == *mark)?;
    (*system != NAMES_WITHOUT_HISTORY).then_some(*system)
}

fn find_other_system_among(holds: impl Fn(&str) -> bool) -> Option<&'static str> {
    let mut systems = OTHER_SYSTEMS.iter().filter(|(mark, _)| holds(mark));
    let (_, system) = systems.find(|(_, system)| *system != JUJUTSU || !holds(REPOSITORY_MARK))?;
    Some(system)
}
