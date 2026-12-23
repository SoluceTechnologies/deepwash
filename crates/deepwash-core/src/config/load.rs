use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use super::parse::parse_config;
use super::{Config, ConfigError};
use crate::platform::Dirs;

const CONFIG_FILE_NAME: &str = "config.toml";

#[derive(Debug, Default)]
pub struct Loaded {
    pub config: Config,
    pub warnings: Vec<String>,
    pub broken: Option<ConfigError>,
}

pub fn load(dirs: &Dirs) -> Loaded {
    let file = locate_config_file(dirs);
    match read_text(&file) {
        Ok(text) => parse_config(&text, &dirs.home, &file),
        Err(error) => Loaded {
            broken: Some(error),
            ..Loaded::default()
        },
    }
}

pub(super) fn locate_config_file(dirs: &Dirs) -> PathBuf {
    dirs.config.join(CONFIG_FILE_NAME)
}

pub(super) fn read_text(file: &Path) -> Result<String, ConfigError> {
    match fs::read_to_string(file) {
        Ok(text) => Ok(text),
        Err(error) if is_missing(file, &error) => Ok(String::new()),
        Err(source) => Err(ConfigError::Unreadable {
            file: file.to_path_buf(),
            source,
        }),
    }
}

fn is_missing(file: &Path, error: &io::Error) -> bool {
    if error.kind() != io::ErrorKind::NotFound {
        return false;
    }
    for path in file.ancestors() {
        match fs::symlink_metadata(path) {
            Ok(_) => return path != file && fs::metadata(path).is_ok_and(|found| found.is_dir()),
            Err(error) if error.kind() == io::ErrorKind::NotFound => {}
            Err(_) => return false,
        }
    }
    false
}
