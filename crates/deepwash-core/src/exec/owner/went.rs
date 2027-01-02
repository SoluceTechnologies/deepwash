use std::path::Path;

use super::removal_offer::NoRemoval;
use super::removal_question::Asked;
use super::row::OwnerRow;
use super::{OwnerError, OwnerTools};
use crate::applications::Source;
use crate::model::CancelToken;

impl OwnerTools {
    pub(super) fn check_that_it_went(
        &self,
        row: &OwnerRow,
        program: &Path,
        (values, known): (&[String], Option<&str>),
    ) -> Result<(), OwnerError> {
        let is_there = match row.command.find_source() {
            Some(Source::Flatpak { .. }) => {
                known.is_some_and(|folder| Path::new(folder).symlink_metadata().is_ok())
            }
            Some(Source::Snap) => self.is_still_listed(row, program, values)?,
            _ => false,
        };
        if is_there {
            return Err(OwnerError::StillThere(row.program));
        }
        Ok(())
    }

    fn is_still_listed(
        &self,
        row: &OwnerRow,
        program: &Path,
        values: &[String],
    ) -> Result<bool, OwnerError> {
        let question = row.question.as_ref().zip(values.first());
        let Some((question, wanted)) = question else {
            return Ok(false);
        };
        let asked = Asked {
            row,
            question,
            program,
            wanted,
            sudo: None,
            is_right_before: false,
        };
        let cause = match self.ask_what_goes(&asked, &CancelToken::new()) {
            Ok(_) => return Ok(true),
            Err(NoRemoval::NotInstalled) => return Ok(false),
            Err(NoRemoval::Unknown(cause)) => cause,
            Err(NoRemoval::NoProgram(name)) => format!("{name} was not found"),
        };
        Err(OwnerError::NotCompared {
            program: row.program,
            cause,
        })
    }
}
