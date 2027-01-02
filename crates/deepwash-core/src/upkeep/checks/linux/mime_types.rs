use std::path::Path;

use crate::applications::NotLocal;
use crate::sanitize::clean_text;
use crate::upkeep::answer::Answer;
use crate::upkeep::checks::folders::has_ending;
use crate::upkeep::computer::Computer;

const FOLDER: &str = ".local/share/mime";
const PACKAGES: &str = "packages";
const WRITTEN_LAST: &str = "version";
const ENDING: &str = ".xml";

pub(in crate::upkeep) fn check(computer: &Computer) -> Answer {
    let folder = computer.home.join(FOLDER);
    match is_older_than_its_packages(computer, &folder) {
        Ok(true) => Answer::needed("File types were added after the list was written"),
        Ok(false) | Err(NotLocal::Missing) => {
            Answer::not_needed("No file type was added after the list was written")
        }
        Err(problem) => {
            let shown = clean_text(folder.as_os_str());
            Answer::unknown(format!("'{shown}' {problem}"))
        }
    }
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
