use std::fs;
use std::io;
use std::path::{Path, PathBuf};

pub fn list_sorted(folder: &Path) -> io::Result<Vec<PathBuf>> {
    let entries = fs::read_dir(folder)?;
    let mut paths: Vec<PathBuf> = entries.flatten().map(|entry| entry.path()).collect();
    paths.sort();
    Ok(paths)
}

pub fn list_if_present(folder: &Path) -> io::Result<Vec<PathBuf>> {
    match list_sorted(folder) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(Vec::new()),
        outcome => outcome,
    }
}

pub fn read_line(file: &Path) -> Option<String> {
    let text = fs::read(file).ok()?;
    Some(String::from_utf8_lossy(&text).trim().to_string()).filter(|line| !line.is_empty())
}

pub fn read_number<Number: std::str::FromStr>(file: &Path) -> Option<Number> {
    read_line(file)?.parse().ok()
}

pub fn find_value<'text>(text: &'text str, name: &str) -> Option<&'text str> {
    let mut lines = text.lines().filter_map(|line| line.split_once('='));
    lines.find_map(|(found, value)| (found == name).then_some(value.trim()))
}
