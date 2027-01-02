use std::fs;
use std::io::{self, ErrorKind};
use std::path::Path;

use crate::bulk::write_bulk_files;
use crate::caches::{list_cache_traps, list_caches, write_small_files};
use crate::dates::pick_modification_time;
use crate::layout::{HARD_LINKED_NAME, UNREADABLE_FOLDER};
use crate::platform::{add_link_outside_tree, make_unreadable, set_modification_time};
use crate::projects::{list_artifacts, list_traps, write_home_files, write_project_sets};
use crate::spec::{MIN_FILES, TreeSpec, Truth};
use crate::totals::set_modification_times_and_measure;

const FILES_PER_PROJECT_SET: u64 = 20_000;

pub fn generate(root: &Path, spec: &TreeSpec) -> io::Result<Truth> {
    refuse_too_few_files(spec.files)?;
    let root = &std::path::absolute(root)?;
    create_empty_folder(root)?;

    let set_count = 1 + spec.files / FILES_PER_PROJECT_SET;
    write_home_files(root)?;
    write_project_sets(root, set_count)?;
    add_links(root)?;
    write_remaining_files(root, spec, set_count)?;
    write_small_files(root, spec.small_files, spec.seed)?;
    lock_private_folder(root, spec.seed)?;

    let measure = set_modification_times_and_measure(root, root, spec.seed)?;
    set_modification_time(root, pick_modification_time(spec.seed, Path::new("")))?;
    Ok(Truth {
        entries: measure.entries,
        allocated_bytes: measure.sizes.total_bytes(),
        artifacts: list_artifacts(set_count),
        traps: list_traps(set_count),
        caches: list_caches(spec.small_files),
        cache_traps: list_cache_traps(),
    })
}

fn refuse_too_few_files(files: u64) -> io::Result<()> {
    if files >= MIN_FILES {
        return Ok(());
    }
    let message = format!("files must be at least {MIN_FILES}");
    Err(io::Error::new(ErrorKind::InvalidInput, message))
}

fn create_empty_folder(root: &Path) -> io::Result<()> {
    fs::create_dir_all(root)?;
    if fs::read_dir(root)?.next().is_none() {
        return Ok(());
    }
    let message = format!("{} is not empty", root.display());
    Err(io::Error::new(ErrorKind::DirectoryNotEmpty, message))
}

fn add_links(root: &Path) -> io::Result<()> {
    fs::hard_link(
        root.join(".npm/_cacache/content-v2").join(HARD_LINKED_NAME),
        root.join("Projects/web-app/node_modules/left")
            .join(HARD_LINKED_NAME),
    )?;
    add_link_outside_tree(root)
}

fn write_remaining_files(root: &Path, spec: &TreeSpec, set_count: u64) -> io::Result<()> {
    let existing_files = set_modification_times_and_measure(root, root, spec.seed)?.files;
    let remaining_files = spec.files.checked_sub(existing_files).ok_or_else(|| {
        io::Error::other(format!(
            "MIN_FILES is below the {existing_files} fixed files"
        ))
    })?;
    write_bulk_files(root, remaining_files, set_count, spec.seed)
}

fn lock_private_folder(root: &Path, seed: u64) -> io::Result<()> {
    let folder = root.join(UNREADABLE_FOLDER);
    set_modification_times_and_measure(root, &folder, seed)?;
    make_unreadable(&folder)
}
