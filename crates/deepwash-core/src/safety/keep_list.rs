use std::path::{Path, PathBuf};

use super::comparable_path::ComparablePath;
use super::forbidden_folder::{ForbiddenFolder, Reach};
use super::location::Location;
use super::system::System;
use super::unasked_mount::ServedMounts;
use super::{Gate, Refusal};

impl Gate {
    pub(super) fn keeps_something(&self) -> bool {
        !self.kept.is_empty()
    }

    pub(super) fn check_keep_list_by_path(&self, path: &Path) -> Result<(), Refusal> {
        let item = ComparablePath::new(System::CURRENT, path);
        let overlaps = self.kept.iter().filter_map(|kept| {
            let overlap = kept.find_overlap_by_path(&item, &item)?;
            Some((kept.path().to_path_buf(), overlap))
        });
        match overlaps.into_iter().next() {
            Some((folder, overlap)) => Err(Refusal::Kept {
                path: path.to_path_buf(),
                folder,
                overlap,
            }),
            None => Ok(()),
        }
    }

    pub(super) fn check_keep_list(&self, location: &Location) -> Result<(), Refusal> {
        let compare = |path: &PathBuf| ComparablePath::new(System::CURRENT, path);
        let item = compare(&location.path);
        let spellings: Vec<_> = location.spellings.iter().map(compare).collect();
        for kept in &self.kept {
            let overlap = spellings
                .iter()
                .find_map(|spelling| kept.find_overlap_by_path(spelling, &item))
                .or_else(|| kept.find_overlap_on_disk(&item, &location.place));
            if let Some(overlap) = overlap {
                return Err(Refusal::Kept {
                    path: location.path.clone(),
                    folder: kept.path().to_path_buf(),
                    overlap,
                });
            }
        }
        Ok(())
    }
}

pub(super) fn keep(path: &Path, served: &ServedMounts) -> ForbiddenFolder {
    let mut kept = ForbiddenFolder::new(System::CURRENT, path.to_path_buf(), Reach::Subtree);
    kept.learn_without_asking(served);
    kept
}
