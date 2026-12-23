use std::collections::{HashMap, HashSet};

use serde::Deserialize;
use serde::de::IgnoredAny;
use toml_edit::{DocumentMut, Item, TableLike};

pub type MemberReader = fn(&str) -> Option<HashSet<String>>;

const MERGE_CONFLICT: &str = "<<<<<<<";
const PACKAGES_FOLDER: &str = "node_modules";
const LOCAL_SOURCES_OF_UV: [&str; 3] = ["virtual", "editable", "directory"];

pub fn choose_member_reader(lock_file: &str) -> Option<MemberReader> {
    match lock_file {
        "package-lock.json" | "npm-shrinkwrap.json" => Some(read_npm_members),
        "pnpm-lock.yaml" => Some(read_pnpm_members),
        "yarn.lock" => Some(read_yarn_members),
        "uv.lock" => Some(read_uv_members),
        _ => None,
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct NpmLock {
    lockfile_version: u32,
    packages: HashMap<String, IgnoredAny>,
}

pub fn read_npm_members(text: &str) -> Option<HashSet<String>> {
    let lock: NpmLock = serde_json::from_str(text).ok()?;
    if !matches!(lock.lockfile_version, 2 | 3) {
        return None;
    }
    let is_installed = |place: &String| place.split('/').any(|step| step == PACKAGES_FOLDER);
    let places = lock.packages.into_keys();
    Some(places.filter(|place| !is_installed(place)).collect())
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
    if !text.lines().any(|line| line == "__metadata:") || has_merge_conflict(text) {
        return None;
    }
    let resolutions = text
        .lines()
        .filter_map(|line| line.strip_prefix("  resolution: "))
        .filter_map(|quoted| serde_json::from_str::<String>(quoted).ok());
    Some(resolutions.filter_map(find_workspace_folder).collect())
}

fn find_workspace_folder(resolution: String) -> Option<String> {
    let (name, folder) = resolution.split_once("@workspace:")?;
    (!name.contains(':')).then(|| folder.to_string())
}

fn has_merge_conflict(text: &str) -> bool {
    text.lines().any(|line| line.starts_with(MERGE_CONFLICT))
}

pub fn read_uv_members(text: &str) -> Option<HashSet<String>> {
    let lock: DocumentMut = text.parse().ok()?;
    if lock.get("version")?.as_integer() != Some(1) {
        return None;
    }
    let members = lock.get("manifest")?.get("members")?.as_array()?;
    let names: HashSet<&str> = members.iter().filter_map(|name| name.as_str()).collect();
    let packages = lock.get("package")?.as_array_of_tables()?.iter();
    let members = packages.filter(|package| {
        let name = package.get("name").and_then(Item::as_str);
        name.is_some_and(|name| names.contains(name))
    });
    let folders = members.filter_map(|package| {
        let source = package.get("source")?.as_table_like()?;
        find_local_folder(source)
    });
    Some(folders.map(str::to_string).collect())
}

fn find_local_folder(source: &dyn TableLike) -> Option<&str> {
    LOCAL_SOURCES_OF_UV
        .iter()
        .find_map(|kind| source.get(kind)?.as_str())
}
