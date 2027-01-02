use std::path::Path;

use super::answer::Going;
use super::fits::fits_what_was_shown;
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
    ) -> Result<(), OwnerError> {
        let uses_sudo = self.uses_sudo_for(row);
        let is_asked = |asked_again| match asked_again {
            AskedAgain::ByTheGuardOnly => false,
            AskedAgain::WithTheRightsOfTheCommand => uses_sudo,
            AskedAgain::InPlaceOfRpm => true,
        };
        let question = row.question.as_ref();
        let question = question.filter(|question| is_asked(question.asked_again));
        let Some((question, wanted)) = question.zip(values.first()) else {
            return Ok(());
        };
        let sudo = uses_sudo.then(|| self.find_sudo().ok_or(OwnerError::Changed));
        let sudo = sudo.transpose()?;
        let asked = Asked {
            row,
            question,
            program,
            wanted,
            sudo: sudo.as_deref(),
            is_right_before: true,
        };
        match self.ask_what_goes(&asked, &CancelToken::new()) {
            Ok(going) => self.compare_again(row, shown.unwrap_or_default(), &going),
            Err(NoRemoval::Unknown(cause)) => Err(OwnerError::NotAskedAgain(cause)),
            Err(_) => Err(OwnerError::NamesOthers(row.program)),
        }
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
        Err(OwnerError::NamesOthers(row.program))
    }
}
