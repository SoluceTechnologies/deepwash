use std::io::{self, Read};
use std::path::{Path, PathBuf};

use crate::platform::{Dirs, open_ordinary_file};

const FILE: &str = "user-dirs.dirs";
const USUAL_SETTINGS: &str = ".config";
const LONGEST_FILE: u64 = 64 * 1024;
const WANTED: [(&str, &str); 2] = [
    ("XDG_DOWNLOAD_DIR", "Downloads"),
    ("XDG_DESKTOP_DIR", "Desktop"),
];

pub fn locate_download_folders(dirs: &Dirs) -> Vec<PathBuf> {
    let settings = dirs.config.parent().map(Path::to_path_buf);
    let settings = settings.into_iter().chain([dirs.home.join(USUAL_SETTINGS)]);
    let text = settings
        .filter_map(|folder| read(&folder.join(FILE)).ok())
        .next()
        .unwrap_or_default();
    let choose = |(name, usual): (&str, &str)| {
        find_folder(&text, name, &dirs.home).unwrap_or_else(|| dirs.home.join(usual))
    };
    WANTED.map(choose).into()
}

fn read(file: &Path) -> io::Result<String> {
    let mut text = Vec::new();
    open_ordinary_file(file)?
        .take(LONGEST_FILE)
        .read_to_end(&mut text)?;
    Ok(String::from_utf8_lossy(&text).into_owned())
}

fn find_folder(text: &str, wanted: &str, home: &Path) -> Option<PathBuf> {
    let mut values = text.lines().filter_map(|line| {
        let (name, value) = line.trim().split_once('=')?;
        let value = value.trim().strip_prefix('"')?.strip_suffix('"')?;
        (name.trim_end() == wanted).then(|| unescape(value))
    });
    let value = values.next_back()?;
    if let Some(below) = value.strip_prefix("$HOME") {
        let below = below.trim_matches('/');
        return Some(if below.is_empty() {
            home.to_path_buf()
        } else {
            home.join(below)
        });
    }
    let folder = PathBuf::from(value);
    folder.is_absolute().then_some(folder)
}

fn unescape(value: &str) -> String {
    let mut letters = value.chars();
    let mut plain = String::new();
    while let Some(letter) = letters.next() {
        let letter = if letter == '\\' {
            letters.next().unwrap_or(letter)
        } else {
            letter
        };
        plain.push(letter);
    }
    plain
}

#[cfg(test)]
mod tests;
