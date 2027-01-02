use std::path::PathBuf;

use crate::safety::GateError;
use crate::sanitize::clean_text;

#[derive(Debug, thiserror::Error)]
pub enum OwnRemovalError {
    #[error(
        "'{}' stands in a folder where Cargo builds, so it is no installed program. Start the one that you installed",
        clean_text(.file.as_os_str())
    )]
    BuildFolder { file: PathBuf },
    #[error(transparent)]
    NoGate(#[from] GateError),
    #[error(
        "the program is no longer what was shown, so nothing was removed. Run the command again"
    )]
    Changed,
    #[error("{cause}, so nothing was removed. To remove the program yourself, run: {command}")]
    NoRights { cause: String, command: String },
}
