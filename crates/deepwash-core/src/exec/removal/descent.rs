use std::ffi::{OsStr, OsString};
use std::io;
use std::path::{Path, PathBuf};

#[cfg(test)]
use super::race::{Step, reach};
use super::system::OpenFolders;
use crate::safety::{Cleared, Refusal, explain_an_only_copy};
use crate::sanitize::escape_text;

pub struct Obstacle {
    pub place: PathBuf,
    pub source: io::Error,
    pub has_removed: bool,
}

impl Obstacle {
    pub fn at_the_item(source: io::Error, has_removed: bool) -> Self {
        Self {
            place: PathBuf::new(),
            source,
            has_removed,
        }
    }
}

pub struct Entry {
    pub name: OsString,
    pub is_folder: bool,
}

const FILES: &str = "files";
const NOTES: &str = "info";

struct Level {
    name: OsString,
    remaining_subfolders: Vec<OsString>,
    last_files: Vec<OsString>,
}

pub fn empty_folder(folders: OpenFolders, cleared: &Cleared) -> Result<bool, Obstacle> {
    let mut descent = Descent {
        folders,
        cleared,
        levels: Vec::new(),
        may_be_a_trash: false,
        has_removed: false,
    };
    descent.empty()?;
    Ok(descent.has_removed)
}

fn may_be_a_trash(subfolders: &[OsString], files: &[OsString]) -> bool {
    subfolders.iter().any(|name| name == NOTES) && files.iter().all(|name| name != FILES)
}

fn order_in_a_trash(name: &OsStr) -> u8 {
    if name == FILES {
        2
    } else {
        u8::from(name == NOTES)
    }
}

struct Descent<'a> {
    folders: OpenFolders,
    cleared: &'a Cleared,
    levels: Vec<Level>,
    may_be_a_trash: bool,
    has_removed: bool,
}

impl Descent<'_> {
    fn empty(&mut self) -> Result<(), Obstacle> {
        self.remove_files(OsString::new())?;
        while let Some(level) = self.levels.last_mut() {
            if let Some(name) = level.remaining_subfolders.pop() {
                self.enter(name)?;
            } else if let Some(name) = level.last_files.pop() {
                self.remove_file(&name)?;
            } else {
                self.leave()?;
            }
        }
        Ok(())
    }

    fn enter(&mut self, name: OsString) -> Result<(), Obstacle> {
        #[cfg(test)]
        reach(Step::EnteringSubfolder);
        match self.folders.enter(&name) {
            Ok(true) => self.remove_files(name),
            Ok(false) => self.remove_file(&name),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
            Err(error) => Err(self.stop_at(&name, error)),
        }
    }

    fn remove_files(&mut self, folder_name: OsString) -> Result<(), Obstacle> {
        let entries = self.folders.list();
        self.levels.push(Level {
            name: folder_name,
            remaining_subfolders: Vec::new(),
            last_files: Vec::new(),
        });
        let entries = entries.map_err(|error| self.stop_at(OsStr::new(""), error))?;
        if let Some(entry) = entries
            .iter()
            .find(|entry| self.cleared.protects(&entry.name))
        {
            let reason = "it appeared during the removal and Deepwash never removes this name";
            return Err(self.stop_at(&entry.name, io::Error::other(reason)));
        }
        self.check_only_copies(&entries)?;
        self.check_notes_may_go()?;
        let (subfolders, files): (Vec<_>, Vec<_>) =
            entries.into_iter().partition(|entry| entry.is_folder);
        let list_names = |entries: Vec<Entry>| entries.into_iter().map(|entry| entry.name);
        let mut subfolders: Vec<OsString> = list_names(subfolders).collect();
        let files: Vec<OsString> = list_names(files).collect();
        if self.levels.len() == 1 && may_be_a_trash(&subfolders, &files) {
            self.may_be_a_trash = true;
            subfolders.sort_by_key(|name| order_in_a_trash(name));
            if let Some(level) = self.levels.last_mut() {
                level.remaining_subfolders = subfolders;
                level.last_files = files;
            }
            return Ok(());
        }
        for file in files {
            self.remove_file(&file)?;
        }
        if let Some(level) = self.levels.last_mut() {
            level.remaining_subfolders = subfolders;
        }
        Ok(())
    }

    fn check_only_copies(&self, entries: &[Entry]) -> Result<(), Obstacle> {
        if self.levels.len() > 1 {
            return Ok(());
        }
        let mut names = entries.iter().map(|entry| &entry.name);
        let Some(name) = names.find(|name| self.cleared.may_be_an_only_copy(name)) else {
            return Ok(());
        };
        let item = self.cleared.target().find_path().unwrap_or(Path::new(""));
        let reason = explain_an_only_copy(name);
        let source = if self.has_removed {
            io::Error::other(reason)
        } else {
            let label = escape_text(item.as_os_str());
            io::Error::other(Refusal::Guard { label, reason })
        };
        Err(self.stop_at(name, source))
    }

    fn look_again_at_the_item(&self) -> Result<(), Obstacle> {
        if !self.cleared.watches_for_only_copies() {
            return Ok(());
        }
        let entries = self.folders.list();
        let entries = entries.map_err(|error| self.stop_at(OsStr::new(""), error))?;
        self.check_only_copies(&entries)
    }

    fn check_notes_may_go(&self) -> Result<(), Obstacle> {
        let is_in_the_notes = self.may_be_a_trash
            && self.levels.len() == 2
            && self.levels.last().is_some_and(|level| level.name == NOTES);
        if is_in_the_notes && self.folders.may_hold_beside(FILES.as_ref()) {
            let reason = "another program put something in the Trash meanwhile, and that stays with its note";
            return Err(Obstacle {
                place: FILES.into(),
                source: io::Error::other(reason),
                has_removed: self.has_removed,
            });
        }
        Ok(())
    }

    fn remove_file(&mut self, name: &OsStr) -> Result<(), Obstacle> {
        let outcome = self.folders.remove_file(name);
        self.record(name, outcome)
    }

    fn leave(&mut self) -> Result<(), Obstacle> {
        let Some(finished) = self.levels.pop() else {
            return Ok(());
        };
        if self.levels.is_empty() {
            return self.look_again_at_the_item();
        }
        #[cfg(test)]
        reach(Step::LeavingSubfolder);
        let outcome = self.folders.leave_and_remove(&finished.name);
        self.record(&finished.name, outcome)
    }

    fn record(&mut self, name: &OsStr, outcome: io::Result<()>) -> Result<(), Obstacle> {
        match outcome {
            Ok(()) => self.has_removed = true,
            Err(error) if error.kind() == io::ErrorKind::NotFound => {}
            Err(error) => return Err(self.stop_at(name, error)),
        }
        Ok(())
    }

    fn stop_at(&self, name: &OsStr, source: io::Error) -> Obstacle {
        let folders = self.levels.iter().map(|level| level.name.as_os_str());
        Obstacle {
            place: folders
                .chain([name])
                .filter(|name| !name.is_empty())
                .collect(),
            source,
            has_removed: self.has_removed,
        }
    }
}
