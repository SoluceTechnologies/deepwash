use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use crate::bulk::{FILES_PER_FOLDER, build_numbered_folder_path};
use crate::layout::{CACHE_TRAPS, CACHES, SMALL_FILES_CACHE};
use crate::random::RandomNumbers;

const SMALLEST_FILE: u64 = 1000;
const LARGEST_FILE: u64 = 4000;

pub fn write_small_files(root: &Path, count: u64, seed: u64) -> io::Result<()> {
    let filler = [b'x'; LARGEST_FILE as usize];
    let mut random = RandomNumbers::from_seed(seed);
    let cache = root.join(SMALL_FILES_CACHE);
    for file_number in 0..count {
        let folder = build_numbered_folder_path(&cache, file_number);
        if file_number.is_multiple_of(FILES_PER_FOLDER) {
            fs::create_dir_all(&folder)?;
        }
        let size = SMALLEST_FILE + random.draw() % (LARGEST_FILE - SMALLEST_FILE + 1);
        fs::write(
            folder.join(format!("{file_number}.bin")),
            &filler[..size as usize],
        )?;
    }
    Ok(())
}

pub fn list_caches(small_files: u64) -> Vec<PathBuf> {
    let small_files_cache = (small_files > 0).then_some(SMALL_FILES_CACHE);
    list_sorted(CACHES.iter().copied().chain(small_files_cache))
}

pub fn list_cache_traps() -> Vec<PathBuf> {
    list_sorted(CACHE_TRAPS.iter().copied())
}

fn list_sorted(paths: impl Iterator<Item = &'static str>) -> Vec<PathBuf> {
    let mut paths: Vec<PathBuf> = paths.map(PathBuf::from).collect();
    paths.sort();
    paths
}
