use serde::{Deserialize, Serialize};

use crate::exec::owner::OwnerError;
use crate::sanitize::clean_text;

const PROGRAM: &str = "deepwash";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "outcome", rename_all = "snake_case")]
pub enum EntryAnswer {
    Removed,
    LeftWhole { reason: String },
    PartlyGone { reason: String },
}

impl EntryAnswer {
    pub(super) fn leave_whole(reason: impl ToString) -> Self {
        Self::LeftWhole {
            reason: reason.to_string(),
        }
    }

    pub fn write(&self) -> String {
        serde_json::to_string(self).unwrap_or_default()
    }

    pub(in crate::exec::owner) fn read(output: Option<&str>) -> Result<(), OwnerError> {
        let mut lines = output.unwrap_or_default().lines();
        let answer = lines.next().filter(|_| lines.next().is_none());
        let answer = answer.and_then(|line| serde_json::from_str(line).ok());
        match answer {
            Some(Self::Removed) => Ok(()),
            Some(Self::LeftWhole { reason }) => {
                Err(OwnerError::EntryLeftWhole(clean_text(reason.as_ref())))
            }
            Some(Self::PartlyGone { reason }) => {
                Err(OwnerError::EntryPartlyGone(clean_text(reason.as_ref())))
            }
            None => Err(OwnerError::Lost {
                program: PROGRAM.into(),
                cause: "it gave no answer".into(),
            }),
        }
    }
}
