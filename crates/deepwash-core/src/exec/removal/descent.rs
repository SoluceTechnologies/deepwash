use std::ffi::{OsStr, OsString};
use std::io;
use std::path::PathBuf;

#[cfg(test)]
use super::race::{Step, reach};
use super::system::OpenFolders;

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

struct Level {
    name: OsString,
    remaining_subfolders: Vec<OsString>,
}

type NameCheck<'a> = &'a dyn Fn(&OsStr) -> bool;

pub fn empty_folder(folders: OpenFolders, is_protected: NameCheck) -> Result<bool, Obstacle> {
    let mut descent = Descent {
        folders,
        is_protected,
        levels: Vec::new(),
        has_removed: false,
    };
    descent.empty()?;
    Ok(descent.has_removed)
}

struct Descent<'a> {
    folders: OpenFolders,
    is_protected: NameCheck<'a>,
    levels: Vec<Level>,
    has_removed: bool,
}

impl Descent<'_> {
    fn empty(&mut self) -> Result<(), Obstacle> {
        self.remove_files(OsString::new())?;
        while let Some(level) = self.levels.last_mut() {
            if let Some(name) = level.remaining_subfolders.pop() {
                self.enter(name)?;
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
        });
        let entries = entries.map_err(|error| self.stop_at(OsStr::new(""), error))?;
        if let Some(entry) = entries
            .iter()
            .find(|entry| (self.is_protected)(&entry.name))
        {
            let reason = "it appeared during the removal and Deepwash never removes this name";
            return Err(self.stop_at(&entry.name, io::Error::other(reason)));
        }
        let (subfolders, files): (Vec<_>, Vec<_>) =
            entries.into_iter().partition(|entry| entry.is_folder);
        for file in files {
            self.remove_file(&file.name)?;
        }
        if let Some(level) = self.levels.last_mut() {
            level.remaining_subfolders = subfolders.into_iter().map(|entry| entry.name).collect();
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
            return Ok(());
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
