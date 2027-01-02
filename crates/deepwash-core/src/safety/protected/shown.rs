use std::path::PathBuf;

use super::open_caches::ExactSpellings;
use super::trash_to_empty::TrashToEmpty;
use crate::model::Method;
use crate::safety::forbidden_folder::{ForbiddenFolder, Overlap};
use crate::safety::system::System;

pub(super) struct Shown<'run> {
    pub spellings: ExactSpellings,
    trash: Option<TrashToEmpty<'run>>,
}

impl<'run> Shown<'run> {
    pub fn read(
        system: System,
        own_home: Option<&[String]>,
        spellings: &'run [PathBuf],
        method: Method,
    ) -> Self {
        Self {
            spellings: ExactSpellings::read(system, spellings),
            trash: TrashToEmpty::recognise(system, own_home, spellings, method),
        }
    }

    pub fn is_open_in(&self, folder: &ForbiddenFolder, overlap: Overlap) -> bool {
        overlap == Overlap::Inside && folder.opens_a_cache_for(&self.spellings)
            || self.trash.is_some_and(|trash| trash.lifts(folder, overlap))
    }

    pub fn is_open_in_home(&self, (home, overlap): &(PathBuf, Overlap)) -> bool {
        self.trash
            .is_some_and(|trash| trash.lifts_home(home, *overlap))
    }
}
