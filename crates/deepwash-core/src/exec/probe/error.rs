use std::time::Duration;

use super::Program;
use crate::model::Size;
use crate::sanitize::clean_text;
use crate::units::format_size;

#[non_exhaustive]
#[derive(Debug, thiserror::Error)]
pub enum ProbeError {
    #[error(
        "{program} was not found in the folders of PATH. Install it, or add its folder to PATH"
    )]
    NotInstalled { program: Program },
    #[error(
        "{program} was not started, because '{place}' stands in the folder in which Deepwash runs or looks. Start Deepwash from another folder"
    )]
    InThisFolder { program: Program, place: String },
    #[error(
        "{program} did not answer within {} s, so it was stopped. Try again when the computer is less busy",
        .limit.as_secs_f64()
    )]
    TooSlow { program: Program, limit: Duration },
    #[error("{program} was stopped, because the work was cancelled")]
    Cancelled { program: Program },
    #[error("{program} failed{}: {message}", describe_code(*.code))]
    Failed {
        program: Program,
        code: Option<i32>,
        message: String,
    },
    #[error(
        "{program} wrote more than {}, so it was stopped. Ask about a smaller folder",
        format_size(Size::Exact(*.limit))
    )]
    OutputTooLarge { program: Program, limit: u64 },
    #[error(
        "{program} was not started, because '{argument}' may change files or start other programs. This is a defect in Deepwash, please report it"
    )]
    NotReadOnly { program: Program, argument: String },
}

impl ProbeError {
    pub(super) fn from_message(program: Program, code: Option<i32>, message: &str) -> Self {
        Self::Failed {
            program,
            code,
            message: clean_text(message.trim().as_ref()),
        }
    }
}

fn describe_code(code: Option<i32>) -> String {
    code.map(|code| format!(" with code {code}"))
        .unwrap_or_default()
}
