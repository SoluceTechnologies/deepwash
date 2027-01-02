use std::path::Path;

use super::checks::{check_is_available, refuse_target};
use super::location::locate;
use super::{Cleared, Gate, Refusal};
use crate::model::{Item, Target};

impl Gate {
    pub(crate) fn check_owner(&self, item: &Item) -> Result<Cleared, Refusal> {
        self.check_folders_of_a_command(item)?;
        self.check_has_a_guard(item, item.find_path().unwrap_or(Path::new("")))?;
        self.ask_guards(item)?;
        Ok(Cleared::new(item.target.clone(), &[]))
    }

    pub(super) fn check_folders_of_a_command(&self, item: &Item) -> Result<(), Refusal> {
        check_is_available(item)?;
        let Target::Owner {
            place,
            also_changes,
            ..
        } = &item.target
        else {
            return Err(refuse_target(item));
        };
        if let Some(sandbox) = self.sandbox() {
            return Err(Refusal::OutsideSandbox {
                label: item.label.clone(),
                sandbox: sandbox.to_path_buf(),
            });
        }
        self.check_is_not_kept(place)?;
        for folder in also_changes {
            match self.check_is_not_kept(folder) {
                Err(Refusal::Gone { .. } | Refusal::UnresolvedParent { .. })
                    if is_missing(folder) => {}
                answer => answer?,
            }
        }
        Ok(())
    }

    fn check_is_not_kept(&self, folder: &Path) -> Result<(), Refusal> {
        self.check_keep_list(&locate(folder, self.link_names())?)
    }
}

fn is_missing(folder: &Path) -> bool {
    folder.try_exists().is_ok_and(|exists| !exists)
}
