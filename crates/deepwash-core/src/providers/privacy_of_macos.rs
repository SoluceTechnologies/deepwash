use std::io;

use crate::safety::System;

pub(super) const FILE_BEHIND_FULL_DISK_ACCESS: &str =
    "Library/Application Support/com.apple.TCC/TCC.db";
pub(super) const FOLDERS_OF_OTHER_APPLICATIONS: [&str; 2] =
    ["Library/Containers", "Library/Group Containers"];
const NOT_PERMITTED: i32 = 1;

pub(super) fn is_refused_by_the_privacy_settings(error: &io::Error, system: System) -> bool {
    system == System::MacOs && error.raw_os_error() == Some(NOT_PERMITTED)
}
