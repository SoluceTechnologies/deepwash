use std::ffi::OsStr;
use std::os::unix::ffi::OsStrExt;
use std::path::Path;

use super::{is_remote_filesystem, parse_mount_table};
use crate::platform::mounts::Mounts;

const TABLE_WITH_BIND_MOUNT: &[u8] = b"\
33 2 259:2 / / rw,relatime shared:1 - ext4 /dev/nvme0n1p2 rw,errors=remount-ro
52 33 259:1 / /boot/efi rw,relatime shared:161 master:2 - vfat /dev/nvme0n1p1 rw
63 33 259:2 /srv/shared /home/user/my\\040project/data rw,noatime - ext4 /dev/nvme0n1p2 rw
70 33 0:51 / /home/user/server rw - nfs4 server:/export rw,vers=4.2
";

fn parse_paths(mount_point: &[u8]) -> Vec<Vec<u8>> {
    let line = [
        b"63 33 259:2 / ".as_slice(),
        mount_point,
        b" rw - ext4 /dev/sda rw\n",
    ]
    .concat();
    parse_mount_table(&line)
        .unwrap()
        .into_iter()
        .map(|mount| mount.path.as_os_str().as_bytes().to_vec())
        .collect()
}

#[test]
fn bind_mount_is_found() {
    let mounts = Mounts::from_entries(parse_mount_table(TABLE_WITH_BIND_MOUNT).unwrap()).unwrap();
    let bind_mount = Path::new("/home/user/my project/data");
    assert_eq!(
        mounts.at_or_below(Path::new("/home/user/my project")),
        Some(bind_mount)
    );
    assert_eq!(mounts.at_or_below(bind_mount), Some(bind_mount));
    assert_eq!(mounts.at_or_below(Path::new("/home/user/other")), None);
    assert!(!mounts.is_known_as_remote(bind_mount));
    assert!(mounts.is_known_as_remote(Path::new("/home/user/server")));
}

#[test]
fn escaped_characters_are_restored() {
    assert_eq!(
        parse_paths(b"/a\\040b\\011c\\012d\\134e"),
        [b"/a b\tc\nd\\e".to_vec()]
    );
    assert_eq!(parse_paths(b"/a\\134040b"), [b"/a\\040b".to_vec()]);
}

#[test]
fn path_that_is_not_unicode_is_kept() {
    let mounts = Mounts::from_entries(
        parse_mount_table(b"1 0 8:1 / /caf\xe9/data rw - ext4 /dev/sda rw\n").unwrap(),
    )
    .unwrap();
    assert_eq!(
        mounts.at_or_below(Path::new(OsStr::from_bytes(b"/caf\xe9"))),
        Some(Path::new(OsStr::from_bytes(b"/caf\xe9/data")))
    );
}

#[test]
fn incomplete_line_refuses_the_whole_table() {
    for damaged_line in [
        "63 33 259:2 /",
        "63 33 259:2 / /data rw shared:1",
        "63 33 259:2 / /data rw shared:1 -",
        "63 33 259:2 / /data rw shared:1 - ext4 /dev/sda",
        "63 33 259:2 / data rw shared:1 - ext4 /dev/sda rw",
    ] {
        let table = [TABLE_WITH_BIND_MOUNT, damaged_line.as_bytes()].concat();
        assert!(parse_mount_table(&table).is_err(), "{damaged_line}");
    }
}

#[test]
fn network_automount_and_fuse_filesystems_are_remote() {
    for name in ["nfs", "nfs4", "cifs", "smb3", "9p", "ceph", "autofs"] {
        assert!(is_remote_filesystem(name.as_bytes()), "{name}");
    }
    for name in ["fuse", "fuse.sshfs", "fuse.rclone"] {
        assert!(is_remote_filesystem(name.as_bytes()), "{name}");
    }
    for name in ["ext4", "btrfs", "tmpfs", "overlay", "fuseblk", "fusectl"] {
        assert!(!is_remote_filesystem(name.as_bytes()), "{name}");
    }
}
