use std::ffi::{OsStr, OsString};
use std::fs::{DirBuilder, File};
use std::io::{self, Write};
use std::os::unix::fs::DirBuilderExt;
use std::path::Path;

use rustix::fs::{AtFlags, CWD, Mode, OFlags, fstat, mkdirat, openat, unlinkat};
use rustix::io::Errno;

use super::note::END_OF_A_NOTE;
#[cfg(test)]
use crate::exec::removal::race::{Step, reach};
use crate::exec::removal::{check_may_be_changed, identify_in};
use crate::exec::trash::TrashError;
use crate::exec::trash::arrival::Arrival;
use crate::exec::trash::error::show;
use crate::platform::{FOLDER, describe_open_file, metadata};

pub const FILES: &str = "files";
const NOTES: &str = "info";
const PRIVATE_FOLDER: u32 = 0o700;
const OTHER_ACCOUNT: &str = "belongs to another account";
const WRITABLE_BY_OTHERS: Mode = Mode::WGRP.union(Mode::WOTH);

pub struct TrashFolders {
    pub files: File,
    pub volume: u64,
    notes: File,
}

impl TrashFolders {
    pub fn find(trash: &Path, item: &Path) -> Result<Option<Self>, TrashError> {
        Visit {
            trash,
            item,
            makes_what_is_missing: false,
        }
        .open()
    }

    pub fn make(trash: &Path, item: &Path) -> Result<Self, TrashError> {
        let visit = Visit {
            trash,
            item,
            makes_what_is_missing: true,
        };
        let missing = || visit.refuse(trash, io::ErrorKind::NotFound.into());
        visit.open()?.ok_or_else(missing)
    }

    pub fn write_note(&self, name: &OsStr, text: &[u8]) -> io::Result<Option<File>> {
        let flags =
            OFlags::WRONLY | OFlags::CREATE | OFlags::EXCL | OFlags::NOFOLLOW | OFlags::CLOEXEC;
        let note = openat(&self.notes, name_note(name), flags, Mode::RUSR | Mode::WUSR);
        let mut note = match note {
            Ok(note) => File::from(note),
            Err(Errno::EXIST) => return Ok(None),
            Err(error) => return Err(error.into()),
        };
        let written = note.write_all(text).and_then(|()| note.sync_all());
        if written.is_err() {
            self.remove_note(name, &note);
        }
        written.map(|()| Some(note))
    }

    pub fn look_at_note(&self, name: &OsStr, note: &File) -> Arrival {
        let wanted = match describe_open_file(note) {
            Ok(wanted) => wanted.identity,
            Err(error) => return Arrival::Unreadable(error),
        };
        Arrival::compare(identify_in(&self.notes, &name_note(name)), wanted)
    }

    #[allow(
        clippy::disallowed_methods,
        reason = "removes the note that this run has just made and still holds open, for an item that did not move"
    )]
    pub fn remove_note(&self, name: &OsStr, note: &File) {
        #[cfg(test)]
        reach(Step::RemovingNote);
        if matches!(self.look_at_note(name, note), Arrival::Same) {
            let _ = unlinkat(&self.notes, name_note(name), AtFlags::empty());
        }
    }
}

fn name_note(name: &OsStr) -> OsString {
    let mut note = name.to_os_string();
    note.push(END_OF_A_NOTE);
    note
}

struct Visit<'run> {
    trash: &'run Path,
    item: &'run Path,
    makes_what_is_missing: bool,
}

impl Visit<'_> {
    fn open(&self) -> Result<Option<TrashFolders>, TrashError> {
        let (Some(data_folder), Some(name)) = (self.trash.parent(), self.trash.file_name()) else {
            return Err(self.refuse(self.trash, io::ErrorKind::InvalidInput.into()));
        };
        let explain = |error: io::Error| self.refuse(data_folder, error);
        self.check_whose_folder_it_would_be_in()?;
        if self.makes_what_is_missing {
            let mut maker = DirBuilder::new();
            let maker = maker.recursive(true).mode(PRIVATE_FOLDER);
            maker.create(data_folder).map_err(explain)?;
        }
        let data_folder = match openat(CWD, data_folder, FOLDER, Mode::empty()) {
            Ok(folder) => File::from(folder),
            Err(Errno::NOENT) => return Ok(None),
            Err(error) => return Err(explain(error.into())),
        };
        let Some(trash) = self.enter(&data_folder, name, self.trash)? else {
            return Ok(None);
        };
        let enter = |name: &str| self.enter(&trash, OsStr::new(name), &self.trash.join(name));
        let (Some(files), Some(notes)) = (enter(FILES)?, enter(NOTES)?) else {
            return Ok(None);
        };
        let volume = describe_open_file(&files).map_err(|error| self.refuse(self.trash, error))?;
        Ok(Some(TrashFolders {
            volume: volume.identity.volume,
            files,
            notes,
        }))
    }

    fn check_whose_folder_it_would_be_in(&self) -> Result<(), TrashError> {
        let mut folders = self.trash.ancestors();
        let found = folders.find_map(|folder| Some((folder, metadata(folder).ok()?)));
        match found {
            Some((_, nearest)) if nearest.owner_is_me == Some(true) => Ok(()),
            Some((folder, _)) => Err(self.say(folder, OTHER_ACCOUNT)),
            None => Err(self.refuse(self.trash, io::ErrorKind::NotFound.into())),
        }
    }

    fn enter(&self, holder: &File, name: &OsStr, place: &Path) -> Result<Option<File>, TrashError> {
        let open = || openat(holder, name, FOLDER, Mode::empty());
        let opened = match open() {
            Err(Errno::NOENT) if !self.makes_what_is_missing => return Ok(None),
            Err(Errno::NOENT) => match mkdirat(holder, name, Mode::from_raw_mode(PRIVATE_FOLDER)) {
                Ok(()) | Err(Errno::EXIST) => open(),
                Err(error) => Err(error),
            },
            answer => answer,
        };
        let folder = match opened {
            Ok(folder) => File::from(folder),
            Err(Errno::LOOP | Errno::NOTDIR) => {
                return Err(self.say(place, "is a link or a file, and not a folder"));
            }
            Err(error) => return Err(self.refuse(place, error.into())),
        };
        self.check_is_private(&folder, place)?;
        Ok(Some(folder))
    }

    fn check_is_private(&self, folder: &File, place: &Path) -> Result<(), TrashError> {
        let explain = |error: io::Error| self.refuse(place, error);
        if describe_open_file(folder).map_err(explain)?.owner_is_me != Some(true) {
            return Err(self.say(place, OTHER_ACCOUNT));
        }
        let mode = fstat(folder)
            .map_err(|error| explain(error.into()))?
            .st_mode;
        if Mode::from_raw_mode(mode).intersects(WRITABLE_BY_OTHERS) {
            let quoted = show(place).replace('\'', r"'\''");
            let problem = format!(
                "can be changed by other accounts. To take this right away from them, run: chmod go-w '{quoted}'. Then scan again"
            );
            return Err(self.say(place, &problem));
        }
        check_may_be_changed(folder).map_err(explain)
    }

    fn say(&self, place: &Path, problem: &str) -> TrashError {
        TrashError::refuse(self.item, format!("'{}' {problem}", show(place)))
    }

    fn refuse(&self, place: &Path, error: io::Error) -> TrashError {
        self.say(place, &format!("cannot be used: {error}"))
    }
}
