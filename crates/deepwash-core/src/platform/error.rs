use std::io;
use std::path::PathBuf;

#[derive(Debug, thiserror::Error)]
pub enum PlatformError {
    #[error("{variable} is not set. Set it to the full path of the folder, then try again")]
    VariableNotSet { variable: &'static str },
    #[error(
        "{variable} is '{}', which is not a full path. Set it to the full path of the folder, then try again",
        .folder.display()
    )]
    VariableNotAbsolute {
        variable: &'static str,
        folder: PathBuf,
    },
    #[error(
        "the home folder '{}' cannot be reached: {source}. Check that it exists and that you can open it",
        .folder.display()
    )]
    HomeNotReachable { folder: PathBuf, source: io::Error },
    #[error(
        "the account of the administrator cannot be read: {0}. Run the same command without sudo, or with 'sudo -H'"
    )]
    AccountNotRead(#[source] io::Error),
    #[error(
        "the account of the administrator has no home folder, so there is no place to write what is removed. Run the same command without sudo"
    )]
    AccountWithoutHome,
}
