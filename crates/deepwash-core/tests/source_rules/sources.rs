use std::fs;
use std::path::{Path, PathBuf};

const HIDDEN_FOLDERS_THAT_COUNT: [&str; 2] = [".cargo", ".github"];

pub fn find_repository() -> PathBuf {
    let repository = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    fs::canonicalize(repository).unwrap()
}

pub fn list_files(folder: &Path) -> Vec<PathBuf> {
    list_files_of(&find_repository(), folder)
}

fn list_files_of(repository: &Path, folder: &Path) -> Vec<PathBuf> {
    let entries = fs::read_dir(folder).unwrap();
    let entries = entries.map(|entry| entry.unwrap());
    entries
        .flat_map(|entry| {
            let path = entry.path();
            if !entry.file_type().unwrap().is_dir() {
                vec![path]
            } else if is_searched(path.strip_prefix(repository).unwrap()) {
                list_files_of(repository, &path)
            } else {
                Vec::new()
            }
        })
        .collect()
}

fn is_searched(folder: &Path) -> bool {
    let name = folder.file_name().unwrap().to_string_lossy();
    let is_hidden = name.starts_with('.');
    folder != Path::new("target")
        && (!is_hidden || HIDDEN_FOLDERS_THAT_COUNT.contains(&name.as_ref()))
}

pub fn list_shipped_sources() -> Vec<PathBuf> {
    let repository = find_repository();
    let crates = repository.join("crates");
    let folders = ["deepwash", "deepwash-core"].map(|name| crates.join(name).join("src"));
    let sources = folders.iter().flat_map(|folder| list_files(folder));
    let is_shipped = |path: &PathBuf| !is_a_test(path.strip_prefix(&repository).unwrap());
    let sources: Vec<PathBuf> = sources.filter(is_shipped).collect();
    assert!(sources.len() > 200, "{}", sources.len());
    sources
}

fn is_a_test(path_in_the_repository: &Path) -> bool {
    let mut names = path_in_the_repository.iter();
    names.any(|name| name == "tests" || name == "tests.rs")
}

#[test]
fn only_the_build_output_at_the_top_is_left_out() {
    for folder in ["crates/a/src/model/target", "crates/a/.cargo", ".github"] {
        assert!(is_searched(Path::new(folder)), "{folder}");
    }
    for folder in ["target", ".git", ".claude", "crates/a/.idea"] {
        assert!(!is_searched(Path::new(folder)), "{folder}");
    }
}
