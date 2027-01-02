use std::borrow::Cow;
use std::path::{Path, PathBuf, is_separator};

pub(super) fn remove_trailing_separator(path: &Path) -> Cow<'_, Path> {
    let bytes = path.as_os_str().as_encoded_bytes();
    let before_last_dot = bytes.strip_suffix(b".").unwrap_or(bytes);
    let ends_with_separator = before_last_dot
        .last()
        .is_some_and(|byte| is_separator(char::from(*byte)));
    if ends_with_separator {
        Cow::Owned(path.components().collect::<PathBuf>())
    } else {
        Cow::Borrowed(path)
    }
}

#[cfg(unix)]
pub(crate) fn read_path_from_output(output: &[u8]) -> Option<PathBuf> {
    use std::os::unix::ffi::OsStrExt;
    Some(std::ffi::OsStr::from_bytes(output).into())
}

#[cfg(windows)]
pub(crate) fn read_path_from_output(output: &[u8]) -> Option<PathBuf> {
    str::from_utf8(output).ok().map(PathBuf::from)
}

#[cfg(test)]
mod tests;
