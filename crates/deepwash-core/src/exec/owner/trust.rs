use std::path::Path;

use super::OwnerTools;
use super::row::OwnerRow;

impl OwnerTools {
    pub(super) fn is_trusted(&self, program: &Path) -> bool {
        !self.is_administrator
            || (self.system_programs).is_changed_only_by_the_administrator(program)
    }

    pub(super) fn explain_untrusted_program(&self, program: &Path) -> Option<String> {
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
}
