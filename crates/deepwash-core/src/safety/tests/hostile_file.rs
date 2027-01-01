use std::path::{Path, PathBuf};

use super::browser_names::{
    CHROMIUM_CACHES, CHROMIUM_DATA, FIREFOX_CACHES, FIREFOX_DATA, WEBKIT_DATA,
};
use super::fixtures::choose_home;
use crate::safety::Overlap;
use crate::safety::comparable_path::ComparablePath;
use crate::safety::system::System;

const HOSTILE_PATHS: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/tests/hostile_paths.txt"
));

const TOKENS: [(&str, &str); 7] = [
    ("{empty}", ""),
    ("{slash}", "/"),
    ("{space}", " "),
    ("{newline}", "\n"),
    ("{escape}", "\u{1b}"),
    ("{delete}", "\u{7f}"),
    ("{next-line}", "\u{85}"),
];

const LISTS: [(&str, &[&str]); 5] = [
    ("{chromium-data}", CHROMIUM_DATA),
    ("{chromium-caches}", CHROMIUM_CACHES),
    ("{firefox-data}", FIREFOX_DATA),
    ("{firefox-caches}", FIREFOX_CACHES),
    ("{webkit-data}", WEBKIT_DATA),
];

#[derive(Debug, Clone, Copy)]
pub struct HostilePath {
    pub system: System,
    pub reason: &'static str,
    pub row: &'static str,
    path: &'static str,
    below: &'static str,
}

impl HostilePath {
    pub fn build_path(&self) -> PathBuf {
        self.build_path_below(choose_home(self.system))
    }

    pub fn build_path_below(&self, home: &str) -> PathBuf {
        let path = expand_home(self.path, home) + self.below;
        let fill_in = |path: String, (token, text): (&str, &str)| path.replace(token, text);
        TOKENS.into_iter().fold(path, fill_in).into()
    }

    pub fn is_listed_below(&self, folder: &str, name: &str) -> bool {
        self.below == name && self.path.replace('\\', "/") == format!("~/{folder}/")
    }

    pub fn is_on_the_line_of(&self, other: &Self) -> bool {
        self.system == other.system && std::ptr::eq(self.path, other.path)
    }

    pub fn is_inside_home(&self) -> bool {
        self.path.starts_with("~/") || self.path.starts_with(r"~\")
    }

    pub fn is_the_cache_of_deepwash(&self) -> bool {
        self.row.ends_with("ache/deepwash") || self.row.ends_with("aches/deepwash")
    }

    pub fn is_meant_for(&self, folder: &Path, overlap: Overlap) -> bool {
        let name = folder.to_string_lossy().to_lowercase();
        match self.row {
            "root" => folder == self.build_path(),
            "above" => overlap == Overlap::Holds,
            row if row.starts_with('*') => name.ends_with(&row[1..]),
            row if row.starts_with('.') => name == row,
            row => {
                let row = expand_home(row, choose_home(self.system));
                let compare = |path: &Path| ComparablePath::new(self.system, path);
                compare(folder) == compare(Path::new(&row))
            }
        }
    }
}

pub fn expand_home(path: &str, home: &str) -> String {
    match path.strip_prefix('~') {
        Some(rest) if !rest.starts_with('{') => format!("{home}{rest}"),
        _ => path.to_string(),
    }
}

pub fn read_hostile_paths() -> Vec<HostilePath> {
    HOSTILE_PATHS.lines().flat_map(read_line).collect()
}

fn read_line(line: &'static str) -> Vec<HostilePath> {
    let mut columns = line.splitn(4, '|').map(str::trim);
    let mut read_column = || {
        columns
            .next()
            .unwrap_or_else(|| panic!("short line: {line}"))
    };
    let systems: &[System] = match read_column() {
        "any" => &[System::Linux, System::MacOs, System::Windows],
        "unix" => &[System::Linux, System::MacOs],
        "linux" => &[System::Linux],
        "macos" => &[System::MacOs],
        "windows" => &[System::Windows],
        unknown => panic!("unknown system {unknown}"),
    };
    let (reason, row, path) = (read_column(), read_column(), read_column());
    let (path, names) = split_list(path);
    let describe = |system: &System, below| HostilePath {
        system: *system,
        reason,
        row,
        path,
        below,
    };
    systems
        .iter()
        .flat_map(|system| names.iter().map(move |below| describe(system, below)))
        .collect()
}

fn split_list(path: &'static str) -> (&'static str, &'static [&'static str]) {
    LISTS
        .iter()
        .find_map(|(token, names)| Some((path.strip_suffix(token)?, *names)))
        .unwrap_or((path, &[""]))
}
