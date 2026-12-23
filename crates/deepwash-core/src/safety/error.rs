use std::io;
use std::path::PathBuf;

#[derive(Debug, thiserror::Error)]
pub enum GateError {
    #[error("nothing can be removed, because the keep list is not known: {message}")]
    BrokenConfig { message: String },
    #[error(
        "the home folder '{}' cannot be reached: {source}. Check that it exists and that you can open it",
        .folder.display()
    )]
    HomeNotReachable { folder: PathBuf, source: io::Error },
    #[error(
        "DEEPWASH_SANDBOX is '{}', which {problem}. Set it to the full path of an existing folder, or unset it",
        .folder.display()
    )]
    UnusableSandbox {
        folder: PathBuf,
        problem: &'static str,
    },
}
