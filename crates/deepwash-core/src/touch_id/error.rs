use std::path::PathBuf;

#[derive(Debug, thiserror::Error)]
pub enum TouchIdError {
    #[error("sudo asks for Touch ID on macOS only, so this is not available on this system")]
    OtherSystem,
    #[error(
        "'{}' does not read a file 'sudo_local', or Apple's '{}' is missing. Touch ID for sudo needs macOS 14 or newer",
        .sudo.display(),
        .template.display()
    )]
    NotOffered { sudo: PathBuf, template: PathBuf },
    #[error(
        "'{}' {problem}, so it is not known whether sudo asks for Touch ID",
        .file.display()
    )]
    NotKnown { file: PathBuf, problem: String },
}
