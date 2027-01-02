use std::path::Path;

use crate::applications::NotLocal;
use crate::upkeep::answer::{Answer, Search};
use crate::upkeep::checks::folders::has_ending;
use crate::upkeep::computer::Computer;

const NAME: &str = "mime";
const PACKAGES: &str = "packages";
const WRITTEN_LAST: &str = "version";
const ENDING: &str = ".xml";

pub(in crate::upkeep) fn check(computer: &Computer) -> Answer {
    let folder = computer.find_folder("XDG_DATA_HOME", ".local/share");
    let folder = folder.join(NAME);
    let mut search = Search::default();
    match is_older_than_its_packages(computer, &folder) {
        Ok(true) => search.found.push(folder.to_string_lossy().into_owned()),
        Ok(false) => {}
        Err(problem) => search.doubt_unless_missing(&folder, &problem),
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
