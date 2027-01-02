use std::path::{Path, PathBuf};

use crate::applications::NotLocal;
use crate::sanitize::clean_text;
use crate::upkeep::Need;
use crate::upkeep::answer::{Answer, count_things};
use crate::upkeep::checks::folders::has_ending;
use crate::upkeep::computer::Computer;

const FOLDER: &str = ".local/share/mime";
const PACKAGES: &str = "packages";
const WRITTEN_LAST: &str = "version";
const ENDING: &str = ".xml";
const ENDINGS: [&str; 2] = [".xml", ".xml.new"];
const LINE_OF_THE_PROGRAM: &[u8] =
    b"<!--Created automatically by update-mime-database. DO NOT EDIT!-->";
const LONGEST_START: u64 = 4_096;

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
        Need::Needed(_) | Need::Unknown(_) => answer.but_not_while(explain_what_is_handmade(
            &list_what_others_made(computer, &folder),
        )),
        _ => answer,
    }
}

fn explain_what_is_handmade(files: &[PathBuf]) -> Option<String> {
    let (first, others) = files.split_first()?;
    let first = clean_text(first.as_os_str());
    Some(match others.len() {
        0 => format!(
            "'{first}' was not made by update-mime-database, which would delete or replace it"
        ),
        count => format!(
            "'{first}' and {} were not made by update-mime-database, which would delete or replace them",
            count_things(count, "other file", "other files")
        ),
    })
}

fn list_what_others_made(computer: &Computer, folder: &Path) -> Vec<PathBuf> {
    let Ok(folder) = computer.local.resolve(folder) else {
        return vec![folder.to_path_buf()];
    };
    let Ok(entries) = computer.local.list_folder(&folder) else {
        return vec![folder];
    };
    let media = entries
        .into_iter()
        .filter(|entry| !entry.ends_with(PACKAGES));
    let found = media.flat_map(|entry| {
        if !is_in_its_place(computer, &entry) {
            return vec![entry];
        }
        if !computer.local.is_folder(&entry).unwrap_or(true) {
            return Vec::new();
        }
        let Ok(files) = computer.local.list_folder(&entry) else {
            return vec![entry];
        };
        let types = files.into_iter().filter(|file| has_ending(file, &ENDINGS));
        types
            .filter(|file| !is_made_by_the_program(computer, file))
            .collect()
    });
    found.collect()
}

fn is_in_its_place(computer: &Computer, entry: &Path) -> bool {
    let real = computer.local.resolve(entry);
    real.is_ok_and(|real| real == entry)
}

fn is_made_by_the_program(computer: &Computer, file: &Path) -> bool {
    let start = computer.local.read_start(file, LONGEST_START);
    let mut places = start
        .iter()
        .flat_map(|start| start.windows(LINE_OF_THE_PROGRAM.len()));
    is_in_its_place(computer, file) && places.any(|text| text == LINE_OF_THE_PROGRAM)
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
