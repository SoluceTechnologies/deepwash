use std::collections::{HashMap, HashSet};
use std::ffi::OsString;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use super::system::System;
use crate::scan::locking::lock;

type ListNames<'a> = &'a dyn Fn(&Path) -> io::Result<HashSet<OsString>>;

pub(super) struct LinkNames {
    system: System,
    listed: Mutex<HashMap<PathBuf, HashSet<OsString>>>,
}

impl LinkNames {
    pub fn new(system: System) -> Self {
        Self {
            system,
            listed: Mutex::default(),
        }
    }

    pub fn is_listed(&self, link: &Path, list_names: ListNames) -> io::Result<bool> {
        if self.system == System::Linux {
            return Ok(true);
        }
        let (Some(folder), Some(name)) = (link.parent(), link.file_name()) else {
            return Ok(false);
        };
        let mut listed = lock(&self.listed);
        if listed.get(folder).is_some_and(|names| names.contains(name)) {
            return Ok(true);
        }
        let names = list_names(folder)?;
        let is_listed = names.contains(name);
        listed.insert(folder.to_path_buf(), names);
        Ok(is_listed)
    }
}

pub(super) fn list_names(folder: &Path) -> io::Result<HashSet<OsString>> {
    fs::read_dir(folder)?
        .map(|entry| Ok(entry?.file_name()))
        .collect()
}
