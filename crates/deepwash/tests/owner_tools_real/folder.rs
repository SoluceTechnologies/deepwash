use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};

pub fn list_entries(folder: &Path) -> Vec<PathBuf> {
    let mut found = Vec::new();
    visit(folder, &mut |path, _| found.push(path.to_path_buf()));
    found.sort();
    found
}

pub fn measure(folder: &Path) -> u64 {
    let mut total = 0;
    let mut counted = HashSet::new();
    visit(folder, &mut |_, metadata| {
        if counted.insert(identify(metadata)) || identify(metadata).is_none() {
            total += count_bytes(metadata);
        }
    });
    total
}

#[cfg(unix)]
fn identify(metadata: &fs::Metadata) -> Option<(u64, u64)> {
    use std::os::unix::fs::MetadataExt;

    Some((metadata.dev(), metadata.ino()))
}

#[cfg(windows)]
fn identify(_metadata: &fs::Metadata) -> Option<(u64, u64)> {
    None
}

fn visit(path: &Path, note: &mut dyn FnMut(&Path, &fs::Metadata)) {
    let Ok(metadata) = path.symlink_metadata() else {
        return;
    };
    note(path, &metadata);
    if !metadata.is_dir() {
        return;
    }
    for entry in fs::read_dir(path).into_iter().flatten() {
        visit(&entry.unwrap().path(), note);
    }
}

#[cfg(unix)]
fn count_bytes(metadata: &fs::Metadata) -> u64 {
    use std::os::unix::fs::MetadataExt;

    metadata.blocks() * 512
}

#[cfg(windows)]
fn count_bytes(metadata: &fs::Metadata) -> u64 {
    metadata.len()
}

#[cfg(unix)]
#[test]
fn a_file_with_two_names_counts_once() {
    let folder = tempfile::TempDir::new().unwrap();
    let file = folder.path().join("one");
    fs::write(&file, vec![1; 100_000]).unwrap();
    let with_one_name = measure(folder.path());
    fs::hard_link(&file, folder.path().join("two")).unwrap();
    assert!(measure(folder.path()) < with_one_name + 50_000);
}
