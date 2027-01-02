use std::path::Path;

use super::OwnerTools;
use super::command_line::write_for_a_person;
use super::folders::locate_in_the_system;
use super::row::OwnerRow;
use crate::platform::resolve_path;

impl OwnerTools {
    pub(super) fn acts_as_root(&self) -> bool {
        cfg!(unix) && self.is_administrator
    }

    pub(super) fn leaves_to_its_account(&self, row: &OwnerRow) -> bool {
        self.acts_as_root() && !row.needs_administrator
    }

    pub(super) fn explain_refused_place(
        &self,
        row: &OwnerRow,
        place: &Path,
        words: &[String],
    ) -> Option<String> {
        if !row.needs_administrator || !row.names_its_place() {
            return None;
        }
        let usual = locate_in_the_system(row.empties.write(), self.root(), &[]);
        let usual = usual.unwrap_or_default();
        if place != usual || !resolve_path(&usual).is_ok_and(|real| real == usual) {
            return Some(format!(
                "'{}' is behind a link, and Deepwash empties a folder as the administrator only at its usual place. Move it back there, or empty it yourself",
                usual.display()
            ));
        }
        let changeable = self.system_programs.find_what_others_can_change(&usual)?;
        let command = write_for_a_person(words);
        Some(format!(
            "another account than the one of the administrator can change '{}', which is on the way to '{}', so it could lead a command of the administrator to another folder. Run {command} yourself",
            changeable.display(),
            usual.display()
        ))
    }
}
