use std::path::{Path, PathBuf};

use crate::exec::owner::OwnerTools;
use crate::exec::owner::row::OwnerRow;

impl OwnerTools {
    pub(in crate::exec::owner) fn find_own_program(&self, row: &OwnerRow) -> Option<PathBuf> {
        let program = self.own_program.clone()?;
        let changeable = self.find_what_others_can_change_of(&program, row);
        changeable.is_none().then_some(program)
    }

    pub(in crate::exec::owner) fn explain_own_program(&self, row: &OwnerRow) -> Option<String> {
        let place = self.open_place(&self.locate_entries(row)?).ok()?;
        let entries = self.find_entries(&place, None).ok()?;
        if entries.found.is_empty() {
            return None;
        }
        let program = self.own_program.as_ref()?;
        let changeable = self.find_what_others_can_change_of(program, row)?;
        Some(format!(
            "'{}' is not started as the administrator, because another account can change '{}'. Install Deepwash in a folder that only the administrator can change, then start it from there",
            program.display(),
            changeable.display()
        ))
    }

    fn find_what_others_can_change_of(&self, program: &Path, row: &OwnerRow) -> Option<PathBuf> {
        let changeable = self.system_programs.find_what_others_can_change(program);
        changeable.or_else(|| {
            let disks = [self.root().to_path_buf(), self.locate_entries(row)?];
            (!is_on_one_of_these_disks(program, &disks)).then(|| program.to_path_buf())
        })
    }
}

#[cfg(unix)]
pub(super) fn is_on_one_of_these_disks(program: &Path, disks: &[PathBuf]) -> bool {
    use std::fs;
    use std::os::unix::fs::MetadataExt;

    let read_disk = |path: &Path| fs::metadata(path).map(|found| found.dev());
    let of_the_program = read_disk(program);
    of_the_program.is_ok_and(|disk| {
        disks
            .iter()
            .any(|other| read_disk(other).is_ok_and(|other| other == disk))
    })
}

#[cfg(windows)]
pub(super) fn is_on_one_of_these_disks(_program: &Path, _disks: &[PathBuf]) -> bool {
    false
}
