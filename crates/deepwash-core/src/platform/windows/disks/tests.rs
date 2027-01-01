use windows::Win32::System::WindowsProgramming::{
    DRIVE_CDROM, DRIVE_FIXED, DRIVE_NO_ROOT_DIR, DRIVE_RAMDISK, DRIVE_REMOTE, DRIVE_REMOVABLE,
    DRIVE_UNKNOWN,
};

use super::{judge_drive, may_lead_to_a_server, read_disks};

#[test]
fn only_a_drive_known_as_local_may_be_asked() {
    for kind in [DRIVE_FIXED, DRIVE_REMOVABLE, DRIVE_RAMDISK] {
        assert_eq!(judge_drive(kind), Some(false), "{kind}");
    }
    for kind in [DRIVE_REMOTE, DRIVE_UNKNOWN, 99] {
        assert_eq!(judge_drive(kind), Some(true), "{kind}");
    }
    for kind in [DRIVE_CDROM, DRIVE_NO_ROOT_DIR] {
        assert_eq!(judge_drive(kind), None, "{kind}");
    }
}

#[test]
fn a_letter_without_a_volume_is_listed_only_for_a_server() {
    assert!(may_lead_to_a_server(DRIVE_REMOTE));
    assert!(may_lead_to_a_server(DRIVE_UNKNOWN));
    assert!(!may_lead_to_a_server(DRIVE_FIXED));
    assert!(!may_lead_to_a_server(DRIVE_CDROM));
}

#[test]
fn the_drive_of_the_system_is_local() {
    let disks = read_disks().unwrap();
    let system = std::env::var("SystemDrive").unwrap() + r"\";
    let drive = disks
        .iter()
        .find(|disk| disk.place.as_os_str().eq_ignore_ascii_case(&system));
    assert!(!drive.unwrap().is_remote);
}
