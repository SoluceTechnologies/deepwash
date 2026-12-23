use windows::Win32::Storage::FileSystem::{FILE_ATTRIBUTE_DIRECTORY, FILE_ATTRIBUTE_REPARSE_POINT};

use crate::platform::Kind;

const NAME_SURROGATE_BIT: u32 = 0x2000_0000;

pub fn is_reparse_point(attributes: u32) -> bool {
    attributes & FILE_ATTRIBUTE_REPARSE_POINT.0 != 0
}

pub fn classify(attributes: u32, reparse_tag: u32) -> Kind {
    let is_folder = attributes & FILE_ATTRIBUTE_DIRECTORY.0 != 0;
    let is_reparse_point = is_reparse_point(attributes);
    if is_reparse_point && reparse_tag & NAME_SURROGATE_BIT != 0 {
        Kind::Symlink
    } else if is_folder && is_reparse_point {
        Kind::Other
    } else if is_folder {
        Kind::Dir
    } else {
        Kind::File
    }
}

#[cfg(test)]
mod tests;
