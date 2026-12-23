use std::collections::{HashMap, HashSet};

use serde::Deserialize;
use serde_json::{Map, Value};

pub type MemberReader = fn(&str) -> Option<HashSet<String>>;

const MERGE_CONFLICT: &str = "<<<<<<<";
const PACKAGES_FOLDER: &str = "node_modules";
const SIGNS_OF_NO_INSTALLATION: [&str; 6] = [
    "extraneous",
    "link",
    "dev",
    "optional",
    "devOptional",
    "peer",
];
const YARN_HEADER: &str = "__metadata:";
const KNOWN_YARN_VERSIONS: [&str; 5] = ["4", "5", "6", "8", "10"];

pub fn choose_member_reader(lock_file: &str) -> Option<MemberReader> {
    match lock_file {
        "package-lock.json" | "npm-shrinkwrap.json" => Some(read_npm_members),
        "pnpm-lock.yaml" => Some(read_pnpm_members),
        "yarn.lock" => Some(read_yarn_members),
        _ => None,
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct NpmLock {
    lockfile_version: u32,
    packages: HashMap<String, Map<String, Value>>,
}

pub fn read_npm_members(text: &str) -> Option<HashSet<String>> {
    let lock: NpmLock = serde_json::from_str(text).ok()?;
    if !matches!(lock.lockfile_version, 2 | 3) {
        return None;
    }
    let members = lock
        .packages
        .into_iter()
        .filter(|(place, entry)| !is_among_packages(place) && is_surely_installed(entry));
    Some(members.map(|(place, _)| place).collect())
}

fn is_among_packages(place: &str) -> bool {
    place.split('/').any(|step| step == PACKAGES_FOLDER)
}

fn is_surely_installed(entry: &Map<String, Value>) -> bool {
    let is_denied = |sign: &&str| {
        entry
            .get(*sign)
            .is_none_or(|value| *value == Value::Bool(false))
    };
    SIGNS_OF_NO_INSTALLATION.iter().all(is_denied)
}

pub fn read_pnpm_members(text: &str) -> Option<HashSet<String>> {
    let is_known_version = |line: &str| {
        let version = line.strip_prefix("lockfileVersion:");
        let version = version.map(|version| version.trim().trim_matches('\''));
        version.is_some_and(|version| matches!(version.split_once('.'), Some(("5" | "6" | "9", _))))
    };
    let mut versions = text
        .lines()
        .filter(|line| line.starts_with("lockfileVersion"))
        .peekable();
    versions.peek()?;
    if !versions.all(is_known_version) || has_merge_conflict(text) {
        return None;
    }
    let mut members = HashSet::new();
    let mut is_among_importers = false;
    for line in text.lines() {
        if !line.is_empty() && !line.starts_with(' ') {
            is_among_importers = line == "importers:";
        } else if is_among_importers {
            members.extend(read_yaml_key(line));
        }
    }
    Some(members)
}

fn read_yaml_key(line: &str) -> Option<String> {
    let line = line.strip_prefix("  ")?;
    let (key, _) = line
        .split_once(": ")
        .or(line.strip_suffix(':').map(|key| (key, "")))?;
    let quoted = key
        .strip_prefix('\'')
        .and_then(|key| key.strip_suffix('\''));
    let key = quoted.unwrap_or(key);
    let is_plain = !key.starts_with([' ', '#', '"', '?']) && !key.contains('\'');
    is_plain.then(|| key.to_string())
}

pub fn read_yarn_members(text: &str) -> Option<HashSet<String>> {
    if !has_known_yarn_version(text) || has_merge_conflict(text) {
        return None;
    }
    let resolutions = text
        .lines()
        .filter_map(|line| line.strip_prefix("  resolution: "))
        .filter_map(|quoted| serde_json::from_str::<String>(quoted).ok());
    Some(resolutions.filter_map(find_workspace_folder).collect())
}

fn has_known_yarn_version(text: &str) -> bool {
    let mut from_header = text.lines().skip_while(|line| *line != YARN_HEADER).skip(1);
    let version = from_header
        .next()
        .and_then(|line| line.strip_prefix("  version: "));
    version.is_some_and(|version| KNOWN_YARN_VERSIONS.contains(&version))
        && !from_header.any(|line| line == YARN_HEADER)
}

fn find_workspace_folder(resolution: String) -> Option<String> {
    let (name, folder) = resolution.split_once("@workspace:")?;
    (!name.contains(':')).then(|| folder.to_string())
}

fn has_merge_conflict(text: &str) -> bool {
    text.lines().any(|line| line.starts_with(MERGE_CONFLICT))
}
