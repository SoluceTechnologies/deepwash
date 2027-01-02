use std::path::PathBuf;

use crate::exec::owner::OwnerTools;
use crate::exec::owner::row::OwnerRow;

impl OwnerTools {
    pub(in crate::exec::owner) fn find_own_program(&self) -> Option<PathBuf> {
        let program = self.own_program.clone()?;
        let changeable = self.system_programs.find_what_others_can_change(&program);
        changeable.is_none().then_some(program)
    }

    pub(in crate::exec::owner) fn explain_own_program(&self, row: &OwnerRow) -> Option<String> {
        let place = self.open_place(&self.locate_entries(row)?).ok()?;
        let entries = self.find_entries(&place, None).ok()?;
        if entries.found.is_empty() {
            return None;
        }
        let program = self.own_program.as_ref()?;
        let changeable = self.system_programs.find_what_others_can_change(program)?;
        Some(format!(
            "'{}' is not started as the administrator, because another account can change '{}'. Install Deepwash in a folder that only the administrator can change, then start it from there",
            program.display(),
            changeable.display()
        ))
    }
}
