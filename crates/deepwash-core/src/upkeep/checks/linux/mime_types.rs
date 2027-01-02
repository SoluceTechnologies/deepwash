use std::path::{Path, PathBuf};

use super::data_folders::{find_user_folder, list_system_folders};
use crate::applications::NotLocal;
use crate::upkeep::answer::{Answer, Search};
use crate::upkeep::checks::folders::has_ending;
use crate::upkeep::computer::Computer;

const NAME: &str = "mime";
const PACKAGES: &str = "packages";
const WRITTEN_LAST: &str = "version";
const ENDING: &str = ".xml";

pub(in crate::upkeep) fn check_user(computer: &Computer) -> Answer {
    check(computer, &[find_user_folder(computer, NAME)])
}

pub(in crate::upkeep) fn check_system(computer: &Computer) -> Answer {
    check(computer, &list_system_folders(computer, NAME))
}

fn check(computer: &Computer, folders: &[PathBuf]) -> Answer {
    let mut search = Search::default();
    for folder in folders {
        match is_older_than_its_packages(computer, folder) {
            Ok(true) => search.found.push(folder.to_string_lossy().into_owned()),
            Ok(false) => {}
            Err(problem) => search.doubt_unless_missing(folder, &problem),
        }
    }
    search.judge(
        |_| "File types were added after these files were written".into(),
        "No file type was added after these files were written",
    )
}

fn is_older_than_its_packages(computer: &Computer, folder: &Path) -> Result<bool, NotLocal> {
    let packages = computer.local.resolve(&folder.join(PACKAGES))?;
    let files = computer.local.list_folder(&packages)?;
    let mut last_change = computer.local.describe(&packages)?.modified()?;
    let types = files.iter().filter(|file| has_ending(file, &[ENDING]));
    let mut count = 0;
    for file in types {
        last_change = last_change.max(computer.local.describe(file)?.modified()?);
        count += 1;
    }
    if count == 0 {
        return Ok(false);
    }
    if last_change > computer.now {
        return Err(std::io::Error::other("one of its files has a date in the future").into());
    }
    match computer.local.describe(&folder.join(WRITTEN_LAST)) {
        Ok(written) => Ok(last_change > written.modified()?),
        Err(NotLocal::Missing) => Ok(true),
        Err(problem) => Err(problem),
    }
}
