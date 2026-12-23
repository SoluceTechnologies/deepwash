use std::fs;
use std::io;
use std::path::Path;

use crate::layout::place_in_project_set;
use crate::random::RandomNumbers;

type BulkFolder = (&'static str, &'static str, u64);

const PROJECT_BULK_FOLDERS: &[BulkFolder] = &[
    ("web-app/node_modules", "js", 30),
    ("ui-lib/node_modules", "js", 10),
    ("cli-tool/target/debug/deps", "o", 10),
    ("data-science/.venv/lib/python3.12/site-packages", "py", 10),
    ("android-app/build/intermediates", "class", 8),
    ("cli-tool/src", "rs", 5),
    ("data-science/app", "py", 5),
    ("android-app/src/main/java", "java", 4),
];
const HOME_BULK_FOLDERS: &[BulkFolder] = &[
    (".npm/_cacache/index-v5", "json", 8),
    (".cache/thumbnails", "png", 6),
    ("Documents", "md", 4),
];

const FILES_PER_FOLDER: u64 = 32;
const FOLDERS_PER_GROUP: u64 = 64;

pub fn write_bulk_files(root: &Path, count: u64, set_count: u64, seed: u64) -> io::Result<()> {
    let filler = b"the quick brown fox jumps over the lazy dog\n".repeat(1500);
    let mut random = RandomNumbers::from_seed(seed);
    let bulk_folder_count = PROJECT_BULK_FOLDERS.len() + HOME_BULK_FOLDERS.len();
    let mut written_per_folder = vec![0u64; set_count as usize * bulk_folder_count];
    for _ in 0..count {
        let (bulk_folder_index, (base_folder, extension, _)) = pick_bulk_folder(random.draw())?;
        let is_in_a_project = bulk_folder_index < PROJECT_BULK_FOLDERS.len();
        let (set_index, base_folder) = if is_in_a_project {
            let set_index = random.draw() % set_count;
            (set_index, place_in_project_set(base_folder, set_index))
        } else {
            (0, base_folder.to_string())
        };

        let counter_index = set_index as usize * bulk_folder_count + bulk_folder_index;
        let file_number = written_per_folder[counter_index];
        written_per_folder[counter_index] += 1;

        let folder_number = file_number / FILES_PER_FOLDER;
        let folder = root.join(format!(
            "{base_folder}/m{:04x}/{:02x}",
            folder_number / FOLDERS_PER_GROUP,
            folder_number % FOLDERS_PER_GROUP
        ));
        if file_number.is_multiple_of(FILES_PER_FOLDER) {
            fs::create_dir_all(&folder)?;
        }
        let size = pick_file_size(&mut random);
        let file_name = format!("f{:02}.{extension}", file_number % FILES_PER_FOLDER);
        fs::write(folder.join(file_name), &filler[..size])?;
    }
    Ok(())
}

fn pick_bulk_folder(random_number: u64) -> io::Result<(usize, BulkFolder)> {
    let bulk_folders = || PROJECT_BULK_FOLDERS.iter().chain(HOME_BULK_FOLDERS);
    let total_share: u64 = bulk_folders().map(|(_, _, share)| share).sum();
    let mut position = random_number % total_share;
    for (bulk_folder_index, &bulk_folder) in bulk_folders().enumerate() {
        let (_, _, share) = bulk_folder;
        match position.checked_sub(share) {
            Some(position_after_this_share) => position = position_after_this_share,
            None => return Ok((bulk_folder_index, bulk_folder)),
        }
    }
    Err(io::Error::other("the shares of the bulk folders are empty"))
}

fn pick_file_size(random: &mut RandomNumbers) -> usize {
    let is_large = random.draw().is_multiple_of(200);
    let size = if is_large {
        8192 + random.draw() % 57_344
    } else {
        1 + random.draw() % 3500
    };
    size as usize
}
