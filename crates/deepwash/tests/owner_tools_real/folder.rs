use std::fs;
use std::path::{Path, PathBuf};

pub fn list_entries(folder: &Path) -> Vec<(PathBuf, u64)> {
    let mut found = Vec::new();
    visit(folder, &mut |path, metadata| {
        found.push((path.to_path_buf(), metadata.len()));
    });
    found.sort();
    found
}

pub fn measure(folder: &Path) -> u64 {
    let mut total = 0;
    visit(folder, &mut |_, metadata| total += count_bytes(metadata));
    total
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
