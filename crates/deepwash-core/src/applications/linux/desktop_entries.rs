use std::path::{Path, PathBuf};

use super::exec_line::{find_command_name, list_full_paths, unescape};
use crate::applications::fields::clean_field;
use crate::applications::local_paths::{LocalPaths, NotLocal};
use crate::sanitize::clean_text;

const LARGEST_ENTRY: u64 = 1_000_000;
const DEEPEST_FOLDER: usize = 8;
const EXTENSION: &str = "desktop";
const MAIN_GROUP: &str = "[Desktop Entry]";

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct DesktopEntry {
    pub file: PathBuf,
    pub real_file: PathBuf,
    pub name: Option<String>,
    pub programs: Vec<PathBuf>,
    pub command: Option<String>,
}

#[derive(Default)]
pub(super) struct DesktopEntries {
    pub visible: Vec<DesktopEntry>,
    pub problems: Vec<String>,
}

pub(super) fn read_folder(local: &LocalPaths, folder: &Path) -> DesktopEntries {
    let mut entries = DesktopEntries::default();
    read_below(local, folder, DEEPEST_FOLDER, &mut entries);
    entries
}

fn read_below(local: &LocalPaths, folder: &Path, depth: usize, entries: &mut DesktopEntries) {
    let files = match local.list_folder(folder) {
        Ok(files) => files,
        Err(problem) => {
            entries.problems.extend(problem.explain(folder));
            return;
        }
    };
    for file in files {
        let is_folder = match local.is_folder(&file) {
            Ok(is_folder) => is_folder,
            Err(problem) => {
                entries.problems.extend(problem.explain(&file));
                continue;
            }
        };
        if is_folder && depth > 1 {
            read_below(local, &file, depth - 1, entries);
        } else if is_folder {
            let shown = clean_text(file.as_os_str());
            let why = format!("'{shown}' is too deep below other folders and was not read");
            entries.problems.push(why);
        } else if file.extension().is_some_and(|found| found == EXTENSION) {
            match read_entry(local, &file) {
                Ok(entry) => entries.visible.extend(entry),
                Err(problem) => entries.problems.extend(problem.explain(&file)),
            }
        }
    }
}

fn read_entry(local: &LocalPaths, file: &Path) -> Result<Option<DesktopEntry>, NotLocal> {
    let real_file = local.resolve(file)?;
    let content = local.read_start(&real_file, LARGEST_ENTRY)?;
    Ok(describe(
        &String::from_utf8_lossy(&content),
        file,
        real_file,
    ))
}

pub(super) fn read_name(local: &LocalPaths, file: &Path) -> Option<String> {
    read_entry(local, file).ok().flatten()?.name
}

pub(crate) fn find_key<'a>(content: &'a str, key: &str) -> Option<&'a str> {
    let lines = content.lines().map(str::trim);
    let group = lines
        .skip_while(|line| *line != MAIN_GROUP)
        .skip(1)
        .take_while(|line| !line.starts_with('['));
    let mut values = group.filter_map(|line| line.split_once('='));
    let (_, value) = values.find(|(name, _)| name.trim_end() == key)?;
    Some(value.trim_start())
}

pub(super) fn describe(content: &str, file: &Path, real_file: PathBuf) -> Option<DesktopEntry> {
    let find = |key: &str| find_key(content, key);
    let is_true = |key| find(key) == Some("true");
    if find("Type") != Some("Application") || is_true("NoDisplay") || is_true("Hidden") {
        return None;
    }
    Some(DesktopEntry {
        file: file.to_path_buf(),
        real_file,
        name: find("Name").and_then(|name| clean_field(&unescape(name))),
        programs: find("Exec").map(list_full_paths).unwrap_or_default(),
        command: find("Exec").and_then(find_command_name),
    })
}

pub(super) fn choose_name(name: &str, entries: &[&DesktopEntry]) -> String {
    let has_own_name = |entry: &&&DesktopEntry| {
        let stem = entry.file.file_stem();
        entries.len() == 1 || stem.is_some_and(|stem| stem == name)
    };
    let chosen = entries.iter().find(has_own_name);
    let shown = chosen.and_then(|entry| entry.name.clone());
    shown.unwrap_or_else(|| name.to_string())
}
