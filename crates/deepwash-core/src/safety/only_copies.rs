use std::ffi::OsStr;

use crate::sanitize::clean_text;

pub(crate) fn may_be_an_only_copy(beginnings: &[String], name: &OsStr) -> bool {
    let name = name.to_string_lossy().to_ascii_lowercase();
    let mut beginnings = beginnings.iter();
    beginnings.any(|beginning| name.starts_with(&beginning.to_ascii_lowercase()))
}

pub(crate) fn explain_an_only_copy(name: &OsStr) -> String {
    format!(
        "it holds '{}', which may exist nowhere else. Look at it, move or remove it yourself, then scan again",
        clean_text(name)
    )
}
