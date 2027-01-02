use std::io;
use std::path::PathBuf;

#[derive(Debug, thiserror::Error)]
pub enum OwnFileError {
    #[error(
        "'{}' is not in a folder of Deepwash, so it was left untouched. Report this as a defect",
        .file.display()
    )]
    OutsideOwnFolders { file: PathBuf },
    #[error(
        "'{}' cannot be written: {source}. Check the permissions of the file and its folder, and the free space",
        .file.display()
    )]
    NotWritable { file: PathBuf, source: io::Error },
}
