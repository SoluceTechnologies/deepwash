use std::collections::{HashMap, HashSet};
use std::fs::File;
use std::io::Read;
use std::path::Path;

use serde::Deserialize;
use serde_json::{Map, Value};

use crate::platform::metadata;

pub const NODE_RECORDS: &[&str] = &[
    ".package-lock.json",
    ".yarn-state.yml",
    ".yarn-integrity",
    ".modules.yaml",
];
const LARGEST_RECORD: u64 = 16 * 1024 * 1024;
const PACKAGES_AT_THE_TOP: &str = "node_modules/";
const PACKAGES_INSIDE: &str = "/node_modules/";
const EXTRANEOUS: &str = "extraneous";
const SIGNS_OF_NO_INSTALLATION: [&str; 6] =
    [EXTRANEOUS, "link", "dev", "optional", "devOptional", "peer"];
const PNPM_VERSION: &str = "lockfileVersion: '9.0'";

pub fn read_installed_members(packages: &Path) -> HashSet<String> {
    let present = NODE_RECORDS
        .iter()
        .filter(|record| metadata(&packages.join(record)).is_ok());
    present
        .map(|record| read_members_of(packages, record).unwrap_or_default())
        .reduce(|members, others| &members & &others)
        .unwrap_or_default()
}

fn read_members_of(packages: &Path, record: &str) -> Option<HashSet<String>> {
    match record {
        ".package-lock.json" => read_npm_members(&read_text(&packages.join(record))?),
        ".modules.yaml" => read_pnpm_members(&read_text(&packages.join(".pnpm/lock.yaml"))?),
        _ => None,
    }
}

fn read_text(record: &Path) -> Option<String> {
    let mut text = String::new();
    let file = File::open(record).ok()?;
    let length = file
        .take(LARGEST_RECORD + 1)
        .read_to_string(&mut text)
        .ok()?;
    (length as u64 <= LARGEST_RECORD).then_some(text)
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct NpmRecord {
    lockfile_version: u32,
    packages: HashMap<String, Map<String, Value>>,
}

pub fn read_npm_members(text: &str) -> Option<HashSet<String>> {
    let record: NpmRecord = serde_json::from_str(text).ok()?;
    if !matches!(record.lockfile_version, 2 | 3) {
        return None;
    }
    let mut members = HashSet::new();
    let mut changed_by_hand = HashSet::new();
    let outside = record
        .packages
        .iter()
        .filter(|(place, _)| !place.starts_with(PACKAGES_AT_THE_TOP));
    for (place, entry) in outside {
        match place.split_once(PACKAGES_INSIDE) {
            Some((member, _)) if !is_denied(entry, EXTRANEOUS) => {
                changed_by_hand.insert(member);
            }
            None if is_surely_installed(entry) => {
                members.insert(place.as_str());
            }
            _ => {}
        }
    }
    let untouched = members.difference(&changed_by_hand);
    Some(untouched.map(ToString::to_string).collect())
}

fn is_surely_installed(entry: &Map<String, Value>) -> bool {
    let mut signs = SIGNS_OF_NO_INSTALLATION.iter();
    signs.all(|sign| is_denied(entry, sign))
}

fn is_denied(entry: &Map<String, Value>, sign: &str) -> bool {
    let value = entry.get(sign);
    value.is_none_or(|value| *value == Value::Bool(false))
}

pub fn read_pnpm_members(text: &str) -> Option<HashSet<String>> {
    if text.lines().next() != Some(PNPM_VERSION) {
        return None;
    }
    let importers = text.lines().skip_while(|line| *line != "importers:");
    let entries = importers
        .skip(1)
        .take_while(|line| line.is_empty() || line.starts_with(' '));
    Some(entries.filter_map(read_name_of_block).collect())
}

fn read_name_of_block(line: &str) -> Option<String> {
    let name = line.strip_prefix("  ")?.strip_suffix(':')?;
    let unquoted = name
        .strip_prefix('\'')
        .and_then(|name| name.strip_suffix('\''));
    let name = unquoted.unwrap_or(name);
    let is_plain = !name.starts_with([' ', '#', '"', '?']) && !name.contains('\'');
    is_plain.then(|| name.to_string())
}
