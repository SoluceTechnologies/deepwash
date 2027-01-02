use std::fs::{self, Metadata};
use std::path::Path;

use super::Meta;

pub(crate) fn is_online_only(path: &Path, found: &Meta) -> bool {
    let holds_nothing_here = found.len > 0 && found.allocated == Some(0);
    holds_nothing_here || fs::symlink_metadata(path).is_ok_and(|found| is_marked(&found))
}

#[cfg(windows)]
fn is_marked(found: &Metadata) -> bool {
    use std::os::windows::fs::MetadataExt;

    use windows::Win32::Storage::FileSystem::{
        FILE_ATTRIBUTE_OFFLINE, FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS, FILE_ATTRIBUTE_RECALL_ON_OPEN,
    };

    let marks = FILE_ATTRIBUTE_OFFLINE
        | FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS
        | FILE_ATTRIBUTE_RECALL_ON_OPEN;
    found.file_attributes() & marks.0 != 0
}

#[cfg(target_os = "macos")]
fn is_marked(found: &Metadata) -> bool {
    use std::os::macos::fs::MetadataExt;

    const WITHOUT_ITS_DATA: u32 = 0x4000_0000;
    found.st_flags() & WITHOUT_ITS_DATA != 0
}

#[cfg(target_os = "linux")]
fn is_marked(_found: &Metadata) -> bool {
    false
}
