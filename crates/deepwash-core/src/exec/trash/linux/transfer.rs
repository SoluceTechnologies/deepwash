use std::ffi::OsStr;
use std::fs::File;
use std::io;
use std::path::Path;
use std::thread;
use std::time::Duration;

use rustix::fs::{RenameFlags, renameat_with};
use rustix::io::Errno;

use super::folders::TrashFolders;
use super::say_other_filesystem;
#[cfg(test)]
use crate::exec::removal::race::{Step, reach};
use crate::exec::removal::{OpenItem, identify_in};
use crate::exec::trash::TrashError;
use crate::exec::trash::arrival::Arrival;
use crate::exec::trash::error::show;
use crate::safety::{Refusal, explain_read_error};

const MOST_NOTES: usize = 5;
const TIME_TO_REMOVE_A_NOTE: Duration = Duration::from_millis(5);
const NAME_TOO_LONG: &str = "its name is too long for the filesystem of the Trash, where a note with this name and '.trashinfo' must stand beside it. Shorten its name, then scan again";
const NOTE_GONE: &str = "another program took its note away";
const NOTE_OF_ANOTHER: &str = "the note there belongs to something else";
const NOTE_LOST: &str =
    "another program changes the Trash at this moment, and its note did not stay. Try again";

pub struct Transfer<'run> {
    pub path: &'run Path,
    pub trash: &'run Path,
    pub item: OpenItem,
    pub folders: TrashFolders,
    pub text: Vec<u8>,
}

impl Transfer<'_> {
    pub fn take_name(&self, name: &OsStr) -> Result<bool, TrashError> {
        #[cfg(test)]
        reach(Step::WritingNote);
        let written = self.folders.write_note(name, &self.text);
        let Some(note) = written.map_err(|error| explain_note(self.path, error))? else {
            return Ok(false);
        };
        match self.move_as(name) {
            Ok(true) => self.keep_note(name, note).map(|()| true),
            Err(error @ TrashError::Unclear { .. }) => Err(error),
            not_moved => {
                self.folders.remove_note(name, &note);
                not_moved
            }
        }
    }

    fn move_as(&self, name: &OsStr) -> Result<bool, TrashError> {
        #[cfg(test)]
        reach(Step::ComparingAgain);
        if let Some(refusal) = self.find_change_at_its_place() {
            return Err(refusal);
        }
        #[cfg(test)]
        reach(Step::MovingToTrash);
        let (holder, files) = (self.item.holder(), &self.folders.files);
        let renamed = rename(holder, self.item.name(), files, name);
        #[cfg(test)]
        reach(Step::LookingAtWhatArrived);
        match renamed {
            Ok(()) => self.check_what_arrived(name).map(|()| true),
            Err(Errno::EXIST) => Ok(false),
            Err(Errno::XDEV) => Err(say_other_filesystem(self.trash, self.path)),
            Err(error) => {
                let change = self.find_change_at_its_place();
                Err(change.unwrap_or_else(|| TrashError::left_there(self.path, error)))
            }
        }
    }

    fn find_change_at_its_place(&self) -> Option<TrashError> {
        let path = self.path.to_path_buf();
        match self.look_at(self.item.holder(), self.item.name()) {
            Arrival::Same => None,
            Arrival::Other => Some(Refusal::Replaced { path }.into()),
            Arrival::Missing => Some(Refusal::Gone { path }.into()),
            Arrival::Unreadable(error) => Some(explain_read_error(self.path, error).into()),
        }
    }

    fn look_at(&self, folder: &File, name: &OsStr) -> Arrival {
        Arrival::compare(identify_in(folder, name), self.item.meta().identity)
    }

    fn check_what_arrived(&self, name: &OsStr) -> Result<(), TrashError> {
        match self.look_at(&self.folders.files, name) {
            Arrival::Same => Ok(()),
            Arrival::Other if self.give_back(name) => {
                let path = self.path.to_path_buf();
                Err(Refusal::Replaced { path }.into())
            }
            arrived => Err(self.explain_what_arrived(name, arrived, NOTE_GONE)),
        }
    }

    fn explain_what_arrived(
        &self,
        name: &OsStr,
        arrived: Arrival,
        note_problem: &str,
    ) -> TrashError {
        let shown = show(Path::new(name));
        let reason = match arrived {
            Arrival::Same => format!(
                "it went to the Trash as '{shown}', and {note_problem}, so the Trash does not know where it was"
            ),
            Arrival::Other => format!(
                "something else took its place at the last moment, and that is now in the Trash as '{shown}'. Look at both places"
            ),
            Arrival::Missing => format!(
                "it went to the Trash as '{shown}', and another program took it out of the Trash at the same moment, or emptied the Trash"
            ),
            Arrival::Unreadable(error) => format!(
                "it went to the Trash as '{shown}', and cannot be read there: {error}. Look in the Trash"
            ),
        };
        TrashError::Unclear {
            item: self.path.to_path_buf(),
            reason,
        }
    }

    fn keep_note(&self, name: &OsStr, mut note: File) -> Result<(), TrashError> {
        let mut arrived = Arrival::Same;
        let mut note_problem = NOTE_GONE;
        for _ in 0..MOST_NOTES {
            match self.look_twice_at_note(name, &note) {
                Arrival::Same => return Ok(()),
                Arrival::Missing => {}
                Arrival::Other => {
                    note_problem = NOTE_OF_ANOTHER;
                    break;
                }
                Arrival::Unreadable(_) => break,
            }
            arrived = self.look_at(&self.folders.files, name);
            if !matches!(arrived, Arrival::Same) {
                break;
            }
            match self.folders.write_note(name, &self.text) {
                Ok(Some(written)) => note = written,
                Ok(None) | Err(_) => break,
            }
        }
        if matches!(arrived, Arrival::Same) {
            arrived = self.look_at(&self.folders.files, name);
        }
        if matches!(arrived, Arrival::Same) && self.give_back(name) {
            self.folders.remove_note(name, &note);
            return Err(TrashError::refuse(self.path, NOTE_LOST));
        }
        Err(self.explain_what_arrived(name, arrived, note_problem))
    }

    fn look_twice_at_note(&self, name: &OsStr, note: &File) -> Arrival {
        let first = self.look_at_note(name, note);
        if !matches!(first, Arrival::Same) {
            return first;
        }
        thread::sleep(TIME_TO_REMOVE_A_NOTE);
        self.look_at_note(name, note)
    }

    fn look_at_note(&self, name: &OsStr, note: &File) -> Arrival {
        #[cfg(test)]
        reach(Step::CheckingNote);
        self.folders.look_at_note(name, note)
    }

    fn give_back(&self, name: &OsStr) -> bool {
        #[cfg(test)]
        reach(Step::GivingBack);
        let (holder, files) = (self.item.holder(), &self.folders.files);
        rename(files, name, holder, self.item.name()).is_ok()
    }
}

pub fn explain_note(path: &Path, error: io::Error) -> TrashError {
    if error.raw_os_error() == Some(Errno::NAMETOOLONG.raw_os_error()) {
        return TrashError::refuse(path, NAME_TOO_LONG);
    }
    TrashError::left_there(path, error)
}

#[allow(
    clippy::disallowed_methods,
    reason = "moves one name between two folders held open, from an item the gate has cleared, and replaces nothing"
)]
fn rename(from: &File, name: &OsStr, to: &File, new_name: &OsStr) -> Result<(), Errno> {
    renameat_with(from, name, to, new_name, RenameFlags::NOREPLACE)
}
