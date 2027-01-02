use std::path::{Path, PathBuf};

use super::{Gate, Refusal};
use crate::model::Method;
use crate::scan::Walker;

impl Gate {
    pub fn check_what_another_program_deletes(
        &self,
        folder: &Path,
        walker: &Walker,
    ) -> Result<(), Refusal> {
        let location = self.locate(folder)?;
        let root = folder.parent().unwrap_or(folder);
        let identity = location.meta.identity;
        let cleared = self.clear_place(&location, root, identity, Method::Delete)?;
        self.check_keep_list(&location)?;
        self.check_contents(&cleared, walker).map(drop)
    }

    pub fn check_that_no_file_is_kept(&self, files: &[PathBuf]) -> Result<(), Refusal> {
        if !self.keeps_something() {
            return Ok(());
        }
        files.iter().try_for_each(|file| match self.locate(file) {
            Ok(location) => self.check_keep_list(&location),
            Err(_) => self.check_keep_list_by_path(file),
        })
    }

    pub fn check_that_nothing_kept_goes_with(&self, place: &Path) -> Result<(), Refusal> {
        self.check_keep_list(&self.locate(place)?)
    }
}
