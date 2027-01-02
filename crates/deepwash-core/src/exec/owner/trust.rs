use std::env;
use std::ffi::OsStr;
use std::io;
use std::path::{Path, PathBuf};

use super::row::OwnerRow;
use super::{OwnerError, OwnerFolders, OwnerTools};
use crate::safety::resolve_existing_part;

impl OwnerTools {
    pub(super) fn is_trusted(&self, program: &Path) -> bool {
        !self.is_administrator
            || (self.system_programs).is_changed_only_by_the_administrator(program)
    }

    pub(super) fn explain_danger_as_the_administrator(
        &self,
        row: &OwnerRow,
        program: &Path,
        folders: &OwnerFolders,
    ) -> Option<String> {
        let place = folders.locate(row.empties.write(), self.root(), &[]);
        self.explain_untrusted_program(program)
            .or_else(|| self.explain_untrusted_place(row, &place?))
            .or_else(|| self.explain_another_home(row, folders.home))
            .or_else(|| self.explain_untrusted_settings(row))
    }

    fn explain_untrusted_program(&self, program: &Path) -> Option<String> {
        if self.is_trusted(program) {
            return None;
        }
        Some(format!(
            "another account than the one of the administrator can change {}, or a folder or a link on its way, so Deepwash does not start it as the administrator. Run it from your own account",
            program.display()
        ))
    }

    pub(super) fn explain_untrusted_place(&self, row: &OwnerRow, place: &Path) -> Option<String> {
        let runs_as_the_administrator = row.needs_administrator || self.is_administrator;
        if !runs_as_the_administrator || !row.names_its_place() {
            return None;
        }
        let changeable = self.system_programs.find_what_others_can_change(place)?;
        Some(format!(
            "another account than the one of the administrator can change '{}', which is on the way to '{}', so it could lead a command of the administrator to another folder. Let only the administrator write there, or move the cache to a place where that is so, then scan again",
            changeable.display(),
            place.display()
        ))
    }

    fn explain_another_home(&self, row: &OwnerRow, home: &Path) -> Option<String> {
        if !self.acts_as_root() {
            return None;
        }
        let Some(root) = &self.entry_of_root else {
            return Some(OwnerError::NoEntryOfRoot.to_string());
        };
        if row.needs_administrator || resolve_existing_part(&root.home) == home {
            return None;
        }
        Some(format!(
            "this session of root has the home '{}', and root has '{}', so the command would use another home than the one that is shown. Open a session with 'su -', then start Deepwash there",
            home.display(),
            root.home.display()
        ))
    }

    fn explain_untrusted_settings(&self, row: &OwnerRow) -> Option<String> {
        if !self.acts_as_root() {
            return None;
        }
        let passed_on = self.list_passed_on(row);
        let mut passed_on = passed_on.iter();
        let changeable = passed_on.find(|variable| {
            let mut named = list_full_paths(variable.reveal()).into_iter();
            named.any(|path| self.can_be_made_or_changed_by_others(&path))
        })?;
        Some(format!(
            "{} of this session names a file or a folder that another account than the one of the administrator can change, so root does not read its settings there. Open a session with 'su -', then start Deepwash there",
            changeable.name()
        ))
    }

    fn can_be_made_or_changed_by_others(&self, path: &Path) -> bool {
        let found = self.system_programs.find_what_others_can_change(path);
        found.is_some_and(|found| !is_missing(&found))
    }
}

fn list_full_paths(value: &OsStr) -> Vec<PathBuf> {
    let words = value.to_str().into_iter().flat_map(str::split_whitespace);
    let paths = env::split_paths(value).chain(words.map(PathBuf::from));
    paths.filter(|path| path.is_absolute()).collect()
}

fn is_missing(path: &Path) -> bool {
    path.symlink_metadata()
        .is_err_and(|error| error.kind() == io::ErrorKind::NotFound)
}
