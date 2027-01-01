use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use crate::layout::place_in_project_set;
use crate::random::RandomNumbers;

struct BulkFolder {
    path: &'static str,
    extension: &'static str,
    share_percent: u64,
}

const PROJECT_BULK_FOLDERS: &[BulkFolder] = &[
    BulkFolder {
        path: "web-app/node_modules/left",
        extension: "js",
        share_percent: 30,
    },
    BulkFolder {
        path: "ui-lib/node_modules/right",
        extension: "js",
        share_percent: 10,
    },
    BulkFolder {
        path: "cli-tool/target/debug/deps",
        extension: "o",
        share_percent: 10,
    },
    BulkFolder {
        path: "data-science/.venv/lib/python3.12/site-packages",
        extension: "py",
        share_percent: 10,
    },
    BulkFolder {
        path: "android-app/build/intermediates",
        extension: "class",
        share_percent: 8,
    },
    BulkFolder {
        path: "cli-tool/src",
        extension: "rs",
        share_percent: 5,
    },
    BulkFolder {
        path: "data-science/app",
        extension: "py",
        share_percent: 5,
    },
    BulkFolder {
        path: "android-app/src/main/java",
        extension: "java",
        share_percent: 4,
    },
];
const HOME_BULK_FOLDERS: &[BulkFolder] = &[
    BulkFolder {
        path: ".npm/_cacache/index-v5",
        extension: "json",
        share_percent: 8,
    },
    BulkFolder {
        path: ".cache/thumbnails",
        extension: "png",
        share_percent: 6,
    },
    BulkFolder {
        path: "Documents",
        extension: "md",
        share_percent: 4,
    },
];

pub const FILES_PER_FOLDER: u64 = 32;
const FOLDERS_PER_GROUP: u64 = 64;

const ONE_LARGE_FILE_IN: u64 = 200;
const LARGEST_SMALL_FILE: u64 = 3500;
const SMALLEST_LARGE_FILE: u64 = 8 * 1024;
const LARGE_FILE_LIMIT: u64 = 64 * 1024;

pub fn write_bulk_files(root: &Path, count: u64, set_count: u64, seed: u64) -> io::Result<()> {
    let filler = b"the quick brown fox jumps over the lazy dog\n".repeat(1500);
    let mut random = RandomNumbers::from_seed(seed);
    let bulk_folder_count = PROJECT_BULK_FOLDERS.len() + HOME_BULK_FOLDERS.len();
    let mut written_per_folder = vec![0u64; set_count as usize * bulk_folder_count];
    for _ in 0..count {
        let (bulk_folder_index, bulk_folder) = pick_bulk_folder(random.draw())?;
        let is_in_a_project = bulk_folder_index < PROJECT_BULK_FOLDERS.len();
        let (set_index, base_folder) = if is_in_a_project {
            let set_index = random.draw() % set_count;
            (set_index, place_in_project_set(bulk_folder.path, set_index))
        } else {
            (0, bulk_folder.path.to_string())
        };

        let counter_index = set_index as usize * bulk_folder_count + bulk_folder_index;
        let file_number = written_per_folder[counter_index];
        written_per_folder[counter_index] += 1;

        let folder = build_numbered_folder_path(&root.join(base_folder), file_number);
        if file_number.is_multiple_of(FILES_PER_FOLDER) {
            fs::create_dir_all(&folder)?;
        }
        let size = pick_file_size(&mut random);
        let file_name = format!(
            "f{:02}.{}",
            file_number % FILES_PER_FOLDER,
            bulk_folder.extension
        );
        fs::write(folder.join(file_name), &filler[..size])?;
    }
    Ok(())
}

pub fn build_numbered_folder_path(base_folder: &Path, file_number: u64) -> PathBuf {
    let folder_number = file_number / FILES_PER_FOLDER;
    base_folder.join(format!(
        "m{:04x}/{:02x}",
        folder_number / FOLDERS_PER_GROUP,
        folder_number % FOLDERS_PER_GROUP
    ))
}

fn pick_bulk_folder(random_number: u64) -> io::Result<(usize, &'static BulkFolder)> {
    let bulk_folders = || PROJECT_BULK_FOLDERS.iter().chain(HOME_BULK_FOLDERS);
    let total_share: u64 = bulk_folders().map(|folder| folder.share_percent).sum();
    let mut position = random_number % total_share;
    for (bulk_folder_index, bulk_folder) in bulk_folders().enumerate() {
        match position.checked_sub(bulk_folder.share_percent) {
            Some(position_after_this_share) => position = position_after_this_share,
            None => return Ok((bulk_folder_index, bulk_folder)),
        }
    }
    Err(io::Error::other("the shares of the bulk folders are empty"))
}

fn pick_file_size(random: &mut RandomNumbers) -> usize {
    let is_large = random.draw().is_multiple_of(ONE_LARGE_FILE_IN);
    let size = if is_large {
        SMALLEST_LARGE_FILE + random.draw() % (LARGE_FILE_LIMIT - SMALLEST_LARGE_FILE)
    } else {
        1 + random.draw() % LARGEST_SMALL_FILE
    };
    size as usize
}
