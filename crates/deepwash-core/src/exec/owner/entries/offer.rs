use std::path::Path;

use super::search::{Entries, Entry, FEWEST_DAYS};
use crate::exec::owner::ask::{not_located, write_as_text};
use crate::exec::owner::command_line::CommandLine;
use crate::exec::owner::offer::{NotOffered, Offers, OwnerOffer};
use crate::exec::owner::row::OwnerRow;
use crate::exec::owner::{OwnerError, OwnerFolders, OwnerTools};
use crate::model::Target;

impl OwnerTools {
    pub(in crate::exec::owner) fn offer_entries(
        &self,
        row: &'static OwnerRow,
        folders: &OwnerFolders,
    ) -> Result<Offers, NotOffered> {
        let program = self.find_program(row);
        if self.is_closed || row.starts_a_program() && program.is_none() {
            return Err(NotOffered::NoProgram);
        }
        let place = self.locate_entries(row).ok_or_else(not_located)?;
        if place.symlink_metadata().is_err() {
            return Err(NotOffered::NothingToDo);
        }
        if cfg!(windows) && !self.is_administrator {
            let target = describe(row, Vec::new(), Vec::new(), &place);
            return Ok(Offers {
                found: vec![self.offer_target(row, target)],
                ..Offers::default()
            });
        }
        if self.acts_as_root() && self.entry_of_root.is_none() {
            return Err(NotOffered::Unknown(OwnerError::NoEntryOfRoot.to_string()));
        }
        let entries = self
            .open_place(&place)
            .and_then(|place| Ok((self.find_entries(&place, folders.only_entry)?, place)));
        let (entries, place) = match entries {
            Ok(found) => found,
            Err(reason) => {
                return Ok(Offers {
                    missing: vec![reason],
                    ..Offers::default()
                });
            }
        };
        if entries.found.is_empty() && entries.left_alone == 0 {
            return Err(NotOffered::NothingToDo);
        }
        let left_alone = say_what_is_left_alone(&entries, &place);
        let found = entries.found.into_iter();
        let found = found.map(|entry| self.offer_entry(row, program.as_deref(), &place, entry));
        Ok(Offers {
            found: found.collect::<Result<_, _>>()?,
            left_alone,
            missing: Vec::new(),
        })
    }

    fn offer_entry(
        &self,
        row: &'static OwnerRow,
        program: Option<&Path>,
        place: &Path,
        entry: Entry,
    ) -> Result<OwnerOffer, NotOffered> {
        let path = place.join(&entry.name);
        let values = vec![entry.name, entry.fingerprint];
        let words = match program {
            Some(program) => CommandLine::fill(row, &write_as_text(&path)?, &values)
                .list_words(&write_as_text(program)?, self.uses_sudo_for(row)),
            None => Vec::new(),
        };
        Ok(self.offer_target(row, describe(row, words, values, &path)))
    }

    fn offer_target(&self, row: &'static OwnerRow, target: Target) -> OwnerOffer {
        OwnerOffer {
            row,
            what_goes: Vec::new(),
            why_it_cannot_run: self.explain_why_it_cannot_run(row, &target),
            known_size: None,
            target,
        }
    }
}

fn describe(row: &OwnerRow, words: Vec<String>, values: Vec<String>, path: &Path) -> Target {
    Target::Owner {
        command: row.command,
        command_line: words,
        passed_on: Vec::new(),
        extra: values,
        place: Some(path.to_path_buf()),
        also_changes: Vec::new(),
        shown: None,
    }
}

fn say_what_is_left_alone(entries: &Entries, place: &Path) -> Vec<String> {
    if entries.left_alone == 0 {
        return Vec::new();
    }
    let folders = if cfg!(windows) {
        "they are folders, "
    } else {
        ""
    };
    vec![format!(
        "{} of the things in '{}' are left alone, because {folders}they changed in the last {FEWEST_DAYS} days, they cannot be read whole, or another account than the one of the administrator can change them",
        entries.left_alone,
        place.display()
    )]
}
