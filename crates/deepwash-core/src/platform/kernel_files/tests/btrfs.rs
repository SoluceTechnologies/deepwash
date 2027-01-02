use std::collections::HashSet;

use tempfile::tempdir;

use super::write_files;
use crate::platform::kernel_files::btrfs::find_devices_of_wide_volumes;

#[test]
fn only_a_volume_with_several_devices_is_found() {
    let folder = tempdir().unwrap();
    write_files(
        folder.path(),
        &[
            ("first/devices/sda1", ""),
            ("second/devices/sdb1", ""),
            ("second/devices/dm-3", ""),
            ("features/raid1c34", "0"),
        ],
    );
    let expected = HashSet::from(["sdb1".to_string(), "dm-3".to_string()]);
    assert_eq!(find_devices_of_wide_volumes(folder.path()), expected);
}

#[test]
fn a_computer_without_such_volumes_has_none() {
    let folder = tempdir().unwrap();
    assert!(find_devices_of_wide_volumes(&folder.path().join("btrfs")).is_empty());
}
