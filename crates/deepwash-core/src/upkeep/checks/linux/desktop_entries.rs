use std::collections::HashSet;
use std::path::{Path, PathBuf};

use super::data_folders::{find_user_folder, list_system_folders};
use crate::applications::{NotLocal, find_key};
use crate::upkeep::answer::{Answer, Search, count_things};
use crate::upkeep::checks::folders::{has_ending, is_link_to_nowhere, walk};
use crate::upkeep::computer::Computer;

const NAME: &str = "applications";
const CACHE: &str = "mimeinfo.cache";
const ENDING: &str = ".desktop";
const LARGEST_ENTRY: u64 = 1_000_000;
const LARGEST_CACHE: u64 = 16_000_000;
const FAMILIES_OF_TYPES: [&str; 7] = [
    "application",
    "audio",
    "font",
    "image",
    "text",
    "video",
    "x-scheme-handler",
];

pub(in crate::upkeep) fn check_user(computer: &Computer) -> Answer {
    check(computer, &[find_user_folder(computer, NAME)])
}

pub(in crate::upkeep) fn check_system(computer: &Computer) -> Answer {
    check(computer, &list_system_folders(computer, NAME))
}

fn check(computer: &Computer, folders: &[PathBuf]) -> Answer {
    let mut search = Search::default();
    for folder in folders {
        let cache = folder.join(CACHE);
        match computer.local.read_start(&cache, LARGEST_CACHE) {
            Ok(cache) => compare(
                computer,
                folder,
                &String::from_utf8_lossy(&cache),
                &mut search,
            ),
            Err(NotLocal::Missing) => compare(computer, folder, "", &mut search),
            Err(problem) => search.doubt(&cache, &problem),
        }
    }
    let describe = |count| {
        let applications = count_things(count, "application is", "applications are");
        format!("{applications} missing from this list, or not with each file type")
    };
    search.judge(
        describe,
        "Each application is in this list with its file types",
    )
}

fn compare(computer: &Computer, folder: &Path, cache: &str, search: &mut Search) {
    let known: HashSet<(&str, &str)> = cache
        .lines()
        .filter_map(|line| line.split_once('='))
        .flat_map(|(kind, names)| names.split(';').map(move |name| (kind, name)))
        .collect();
    walk(computer, folder, search, &mut |path, found, search| {
        if found.is_dir() || !has_ending(path, &[ENDING]) {
            return;
        }
        let content = match computer.local.read_start(path, LARGEST_ENTRY) {
            Ok(content) => String::from_utf8_lossy(&content).into_owned(),
            Err(problem) if is_link_to_nowhere(&problem) => return,
            Err(problem) => return search.doubt(path, &problem),
        };
        let name = write_name(folder, path);
        let is_missing = |kind: &&str| !known.contains(&(*kind, name.as_str()));
        if list_types(&content).iter().any(is_missing) {
            search.found.push(name);
        }
    });
}

fn write_name(folder: &Path, entry: &Path) -> String {
    let below = entry.strip_prefix(folder).unwrap_or(entry);
    let names = below.iter().map(|name| name.to_string_lossy());
    names.collect::<Vec<_>>().join("-")
}

fn list_types(content: &str) -> Vec<&str> {
    if !is_well_formed(content) || find_key(content, "Hidden") == Some("true") {
        return Vec::new();
    }
    let types = find_key(content, "MimeType").unwrap_or_default();
    types.split(';').filter(|kind| is_valid(kind)).collect()
}

fn is_well_formed(content: &str) -> bool {
    let lines = content.lines().map(str::trim_start);
    let mut lines = lines.filter(|line| !line.is_empty() && !line.starts_with('#'));
    lines.next().is_some_and(|line| line.starts_with('['))
        && lines.all(|line| line.starts_with('[') || line.contains('='))
}

fn is_valid(kind: &str) -> bool {
    let Some((family, name)) = kind.split_once('/') else {
        return false;
    };
    let is_plain = |letter: char| letter.is_ascii_alphanumeric() || "-+._".contains(letter);
    FAMILIES_OF_TYPES.contains(&family) && !name.is_empty() && name.chars().all(is_plain)
}
