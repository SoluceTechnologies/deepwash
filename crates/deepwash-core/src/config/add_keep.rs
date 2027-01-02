use std::path::{Path, PathBuf};

use super::ConfigError;
use super::keep_list::{append_to_keep, check_only_keep_grew};
use super::load::{locate_config_file, read_text};
use super::parse::{check_path, expand_home, parse_config};
use crate::exec::replace_file;
use crate::platform::Dirs;
use crate::run_lock::wait_for_lock;

const LOCK_FILE_NAME: &str = "config.lock";

pub(crate) fn locate_lock_of_the_settings(dirs: &Dirs) -> PathBuf {
    dirs.state.join(LOCK_FILE_NAME)
}

pub fn add_keep(dirs: &Dirs, path: &Path) -> Result<(), ConfigError> {
    let _held_until_replaced = wait_for_lock(dirs, LOCK_FILE_NAME)?;
    let file = locate_config_file(dirs);
    let text = read_text(&file)?;
    let loaded = parse_config(&text, &dirs.home, &file);
    if let Some(error) = loaded.broken {
        return Err(error);
    }
    let expanded = check_path(&expand_home(path, &dirs.home), path, "keep", &file)?;
    let written_path = path.to_str().ok_or_else(|| ConfigError::NotUnicode {
        path: path.to_path_buf(),
    })?;
    if loaded.config.keep.contains(&expanded) {
        return Ok(());
    }
    let updated = append_to_keep(&text, written_path, &file)?;
    check_only_keep_grew(&loaded, &updated, &expanded, &dirs.home, &file)?;
    replace_file(dirs, &file, updated.as_bytes())?;
    Ok(())
}
