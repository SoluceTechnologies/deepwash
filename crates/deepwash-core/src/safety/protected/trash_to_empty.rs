use std::path::{Path, PathBuf};

use super::open_caches::split_exactly;
use crate::model::Method;
use crate::safety::forbidden_folder::{ForbiddenFolder, Overlap, Reach};
use crate::safety::system::System;

const TRASH_OF_MACOS: &str = ".Trash";

#[derive(Debug, Clone, Copy)]
pub(super) struct TrashToEmpty<'run> {
    trash: &'run Path,
    home: &'run Path,
}

impl<'run> TrashToEmpty<'run> {
    pub fn recognise(
        system: System,
        own_home: Option<&[String]>,
        spellings: &'run [PathBuf],
        method: Method,
    ) -> Option<Self> {
        if system != System::MacOs || method != Method::EmptyContents {
            return None;
        }
        let mut names = own_home?.to_vec();
        names.push(TRASH_OF_MACOS.into());
        let is_the_trash = |path: &PathBuf| split_exactly(system, path).as_ref() == Some(&names);
        let trash = spellings.last()?;
        let home = trash.parent()?;
        let is_opened = spellings.iter().all(is_the_trash);
        is_opened.then_some(Self { trash, home })
    }

    pub fn lifts(self, folder: &ForbiddenFolder, overlap: Overlap) -> bool {
        match (folder.reach(), overlap) {
            (Reach::DirectContents, Overlap::DirectlyInside) => folder.path() == self.home,
            (Reach::Exact, Overlap::Same) => folder.path() == self.trash,
            _ => false,
        }
    }

    pub fn lifts_home(self, home: &Path, overlap: Overlap) -> bool {
        overlap == Overlap::DirectlyInside && home == self.home
    }
}
