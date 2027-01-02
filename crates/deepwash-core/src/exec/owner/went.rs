use std::path::Path;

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
            Some(Source::Snap) => self.is_still_listed(row, program, values),
            _ => false,
        };
        if is_there {
            return Err(OwnerError::StillThere(row.program));
        }
        Ok(())
    }

    fn is_still_listed(&self, row: &OwnerRow, program: &Path, values: &[String]) -> bool {
        let question = row.question.as_ref().zip(values.first());
        question.is_some_and(|(question, wanted)| {
            let asked = Asked {
                row,
                question,
                program,
                wanted,
                sudo: None,
                is_right_before: false,
            };
            self.ask_what_goes(&asked, &CancelToken::new()).is_ok()
        })
    }
}
