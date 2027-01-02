use std::path::PathBuf;

use crate::exec::OwnFileError;
use crate::sanitize::clean_text;

#[derive(Debug, thiserror::Error)]
pub enum TouchIdError {
    #[error(
        "Touch ID for sudo exists on macOS only, so 'deepwash touchid' is not available on this system"
    )]
    OtherSystem,
    #[error(
        "'{}' does not read a file 'sudo_local', or Apple's '{}' is missing. Touch ID for sudo needs macOS 14 or newer",
        .sudo.display(),
        .template.display()
    )]
    NotOffered { sudo: PathBuf, template: PathBuf },
    #[error("'{}' {problem}, so it was left alone", .file.display())]
    Unusable { file: PathBuf, problem: String },
    #[error(
        "Touch ID for sudo is on, but not through Deepwash. To turn it off, take the line with 'pam_tid.so' out of '{}' yourself",
        .file.display()
    )]
    NotOurs { file: PathBuf },
    #[error("'{}' changed after it was shown. Run the command again", .file.display())]
    Changed { file: PathBuf },
    #[error(transparent)]
    NotPrepared(#[from] OwnFileError),
    #[error("nothing was changed: {}", clean_text(.cause.as_ref()))]
    NothingChanged { cause: String },
    #[error("the change did not work, and the file is as it was before: {}", clean_text(.cause.as_ref()))]
    TakenBack { cause: String },
    #[error(
        "'{}' may be damaged, and it could not be taken back: {}. Keep this terminal open and try 'sudo -v'. If sudo does not work any more, run this command, which asks for the password without sudo: osascript -e 'do shell script \"/bin/rm -f /etc/pam.d/sudo_local\" with administrator privileges'",
        .file.display(),
        clean_text(.cause.as_ref())
    )]
    NotTakenBack { file: PathBuf, cause: String },
}
