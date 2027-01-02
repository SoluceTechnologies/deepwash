use std::path::Path;

use super::answer::Going;
use super::fits::fits_what_was_shown;
use super::private_folder::PrivateFolder;
use super::removal_offer::NoRemoval;
use super::removal_question::Asked;
use super::row::{AskedAgain, OwnerRow};
use super::still_installed::is_among;
use super::{OwnerError, OwnerTools};
use crate::model::CancelToken;

impl OwnerTools {
    pub(super) fn ask_right_before(
        &self,
        row: &OwnerRow,
        program: &Path,
        (values, shown): (&[String], Option<&str>),
    ) -> Result<Option<PrivateFolder>, OwnerError> {
        let Some((question, wanted)) = row.question.as_ref().zip(values.first()) else {
            return Ok(None);
        };
        let sudo = match question.asked_again {
            AskedAgain::WithTheRightsOfTheCommand if self.uses_sudo_for(row) => {
                Some(self.find_sudo().ok_or(OwnerError::Changed)?)
            }
            AskedAgain::ForItsFolder => None,
            AskedAgain::WithTheRightsOfTheCommand | AskedAgain::ByTheGuardOnly => return Ok(None),
        };
        let asked = Asked {
            row,
            question,
            program,
            wanted,
            sudo: sudo.as_deref(),
        };
        let (going, folder) =
            self.ask_what_goes(&asked, &CancelToken::new())
                .map_err(|problem| match problem {
                    NoRemoval::Unknown(cause) => OwnerError::NotAskedAgain(cause),
                    _ => OwnerError::Changed,
                })?;
        self.compare_again(row, shown.unwrap_or_default(), &going)?;
        Ok(folder)
    }

    fn compare_again(&self, row: &OwnerRow, shown: &str, going: &Going) -> Result<(), OwnerError> {
        if going.compared == shown {
            return Ok(());
        }
        let source = row.command.find_source().ok_or(OwnerError::Changed)?;
        let installed = self.list_installed_packages(source, &CancelToken::new());
        let installed = installed.map_err(OwnerError::NotAskedAgain)?;
        let is_still_installed = |name: &str| is_among(&installed, source, name);
        if fits_what_was_shown(shown, &going.compared, &is_still_installed) {
            return Ok(());
        }
        Err(OwnerError::Changed)
    }
}
