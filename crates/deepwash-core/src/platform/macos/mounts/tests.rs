use super::is_remote_filesystem;

#[test]
fn network_automount_and_fuse_filesystems_are_remote() {
    assert!(is_remote_filesystem(b"nfs", false));
    assert!(is_remote_filesystem(b"smbfs", false));
    assert!(is_remote_filesystem(b"autofs", true));
    assert!(is_remote_filesystem(b"macfuse", true));
    assert!(is_remote_filesystem(b"osxfuse", true));
}

#[test]
fn local_disks_are_not_remote() {
    assert!(!is_remote_filesystem(b"apfs", true));
    assert!(!is_remote_filesystem(b"hfs", true));
}
