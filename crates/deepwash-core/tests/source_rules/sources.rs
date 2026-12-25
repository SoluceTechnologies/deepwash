use std::fs;
use std::path::{Path, PathBuf};

const HIDDEN_FOLDERS_THAT_COUNT: [&str; 2] = [".cargo", ".github"];

pub fn find_repository() -> PathBuf {
    let repository = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    fs::canonicalize(repository).unwrap()
}

pub fn list_files(folder: &Path) -> Vec<PathBuf> {
    let entries = fs::read_dir(folder).unwrap();
    let entries = entries.map(|entry| entry.unwrap());
    entries
        .flat_map(|entry| {
            if !entry.file_type().unwrap().is_dir() {
                vec![entry.path()]
            } else if is_searched(&entry.file_name().to_string_lossy()) {
                list_files(&entry.path())
            } else {
                Vec::new()
            }
        })
        .collect()
}

fn is_searched(folder: &str) -> bool {
    let is_hidden = folder.starts_with('.');
    folder != "target" && (!is_hidden || HIDDEN_FOLDERS_THAT_COUNT.contains(&folder))
}

pub fn list_shipped_sources() -> Vec<PathBuf> {
    let crates = find_repository().join("crates");
    let folders = ["deepwash", "deepwash-core"].map(|name| crates.join(name).join("src"));
    let sources = folders.iter().flat_map(|folder| list_files(folder));
    let sources: Vec<PathBuf> = sources.filter(|path| !is_a_test(path)).collect();
    assert!(sources.len() > 200, "{}", sources.len());
    sources
}

fn is_a_test(path: &Path) -> bool {
    let mut names = path.components().map(|name| name.as_os_str());
    names.any(|name| name == "tests" || name == "tests.rs")
}
