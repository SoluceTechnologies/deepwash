use std::path::Path;

use super::explained_types::read_explained_types;
use crate::applications::NotLocal;
use crate::sanitize::clean_text;
use crate::upkeep::Need;
use crate::upkeep::answer::Answer;
use crate::upkeep::checks::folders::has_ending;
use crate::upkeep::computer::Computer;

const FOLDER: &str = ".local/share/mime";
const PACKAGES: &str = "packages";
const WRITTEN_LAST: &str = "version";
const ENDING: &str = ".xml";
const MEDIA_TYPES: [&str; 16] = [
    "all",
    "uri",
    "print",
    "text",
    "application",
    "image",
    "audio",
    "inode",
    "video",
    "message",
    "model",
    "multipart",
    "x-content",
    "x-epoc",
    "x-scheme-handler",
    "font",
];

pub(in crate::upkeep) fn check(computer: &Computer) -> Answer {
    let folder = computer.home.join(FOLDER);
    let answer = match is_older_than_its_packages(computer, &folder) {
        Ok(true) => Answer::needed("File types were added after the list was written"),
        Ok(false) | Err(NotLocal::Missing) => {
            Answer::not_needed("No file type was added after the list was written")
        }
        Err(problem) => {
            let shown = clean_text(folder.as_os_str());
            Answer::unknown(format!("'{shown}' {problem}"))
        }
    };
    match answer.need {
        Need::Needed(_) | Need::Unknown(_) => {
            answer.and_deletes(&list_what_goes(computer, &folder))
        }
        _ => answer,
    }
}

fn list_what_goes(computer: &Computer, folder: &Path) -> Vec<String> {
    let explained = read_explained_types(computer, &folder.join(PACKAGES));
    let is_explained = |name: &String| {
        let name = name.strip_suffix(ENDING);
        name.is_some_and(|name| explained.contains(name))
    };
    let mut deleted = Vec::new();
    for media in MEDIA_TYPES {
        let files = match computer.local.list_folder(&folder.join(media)) {
            Ok(files) => files,
            Err(NotLocal::Missing) => continue,
            Err(problem) => {
                deleted.push(format!("what '{media}' holds, which {problem}"));
                continue;
            }
        };
        let types = files.iter().filter(|file| has_ending(file, &[ENDING]));
        let names = types.filter_map(|file| file.file_name());
        let names = names.map(|name| format!("{media}/{}", name.to_string_lossy()));
        deleted.extend(names.filter(|name| !is_explained(name)));
    }
    deleted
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
