use std::env;
use std::fs;
use std::path::{Path, PathBuf};

use super::row::OwnerRow;
use super::table::find_row;
use super::{OwnerFolders, OwnerTools};
use crate::model::OwnerCommand;
use crate::safety::System;

const SCRIPT_OF_WINDOWS: &str = "cmd";

impl OwnerTools {
    pub(crate) fn explain_unusable_program(
        &self,
        command: OwnerCommand,
        system: System,
        folders: &OwnerFolders,
    ) -> Option<String> {
        let row = find_row(command, system).filter(|row| row.starts_a_program())?;
        if self.is_closed || self.find_program(row).is_some() {
            return None;
        }
        if row.starts_deepwash() {
            return self.explain_own_program(row);
        }
        let place = folders.locate(row.empties.write(), self.root(), &[])?;
        let folder = if row.empties_a_folder() {
            place.as_path()
        } else {
            place.parent()?
        };
        fs::symlink_metadata(folder).ok()?;
        self.find_unusable_program(row)
    }

    fn find_unusable_program(&self, row: &OwnerRow) -> Option<String> {
        if row.needs_administrator {
            let of_the_system = self.system_programs.write_search_path();
            let of_the_system =
                env::split_paths(&of_the_system).map(|folder| folder.join(row.program));
            if let Some(file) = of_the_system.into_iter().find(|file| is_a_program(file)) {
                return Some(format!(
                    "'{}' is not started as the administrator, because another account can change it, or a folder or a link on its way",
                    file.display()
                ));
            }
            return self.find_in_path(row.program).map(|file| {
                format!(
                    "'{}' is not started as the administrator, because it is outside the folders of the system, such as /usr/bin",
                    file.display()
                )
            });
        }
        if row.system == System::Windows {
            let script = format!("{}.{SCRIPT_OF_WINDOWS}", row.program);
            return self.find_in_path(&script).map(|file| {
                format!(
                    "'{}' is a script, and only a {}.exe is started",
                    file.display(),
                    row.program
                )
            });
        }
        self.find_in_path(row.program).map(|file| {
            format!(
                "'{}' is not started, because it is in the folder or the repository where Deepwash was started",
                file.display()
            )
        })
    }

    fn find_in_path(&self, file_name: &str) -> Option<PathBuf> {
        let folders = env::split_paths(&self.search_path).filter(|folder| folder.is_absolute());
        let mut files = folders.map(|folder| folder.join(file_name));
        files.find(|file| is_a_program(file))
    }
}

fn is_a_program(file: &Path) -> bool {
    crate::exec::probe::is_executable(file)
}
