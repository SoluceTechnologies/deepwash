use std::ffi::OsStr;
use std::os::unix::ffi::OsStrExt;
use std::path::Path;

use super::{is_remote_filesystem, parse_mount_table};
use crate::platform::mounts::{MountedThere, Mounts};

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

const PLACE: &str = "/var/cache/pacman/pkg";

fn find_what_is_at(place: &str, lines: &[&str]) -> MountedThere {
    let table = lines.join("\n");
    let mounts = Mounts::from_entries(parse_mount_table(table.as_bytes()).unwrap());
    mounts.unwrap().find_what_is_mounted_at(Path::new(place))
}

#[test]
fn a_folder_without_a_mount_and_one_with_a_disk_of_its_own_are_themselves() {
    let root = "33 2 259:2 / / rw - ext4 /dev/sda1 rw";
    assert_eq!(find_what_is_at(PLACE, &[root]), MountedThere::Nothing);
    let disk = "60 33 8:17 / /var/cache/pacman/pkg rw - ext4 /dev/sdb1 rw";
    assert_eq!(
        find_what_is_at(PLACE, &[root, disk]),
        MountedThere::ItsOwnFolder
    );
}

#[test]
fn a_folder_that_shows_another_one_names_it() {
    let root = "33 2 259:2 / / rw - ext4 /dev/sda1 rw";
    let home = "34 33 8:1 / /home rw - ext4 /dev/sda2 rw";
    let disk = "35 33 8:17 / /home/zoe/Documents rw - ext4 /dev/sdb1 rw";
    for (lines, other) in [
        (
            [
                root,
                home,
                "60 33 8:1 /zoe/Documents /var/cache/pacman/pkg rw - ext4 /dev/sda2 rw",
            ],
            "/home/zoe/Documents",
        ),
        (
            [
                root,
                disk,
                "60 33 8:17 / /var/cache/pacman/pkg rw - ext4 /dev/sdb1 rw",
            ],
            "/home/zoe/Documents",
        ),
        (
            [
                root,
                home,
                "60 33 8:99 /seen/nowhere /var/cache/pacman/pkg rw - ext4 /dev/sdz rw",
            ],
            "/seen/nowhere",
        ),
    ] {
        let found = find_what_is_at(PLACE, &lines);
        assert_eq!(found, MountedThere::AnotherFolder(other.into()));
    }
}

#[test]
fn the_store_of_nixos_mounted_on_itself_is_itself() {
    let root = "33 2 259:2 / / rw - ext4 /dev/sda1 rw";
    let bound = "60 33 259:2 /nix/store /nix/store ro - ext4 /dev/sda1 rw";
    let disk = "34 33 8:17 / /nix rw - ext4 /dev/sdb1 rw";
    let bound_on_the_disk = "60 34 8:17 /store /nix/store ro - ext4 /dev/sdb1 rw";
    let subvolume = "34 33 0:30 /@nix /nix rw - btrfs /dev/sda1 rw,subvolid=257,subvol=/@nix";
    let bound_on_the_subvolume =
        "60 34 0:30 /@nix/store /nix/store ro - btrfs /dev/sda1 rw,subvolid=257,subvol=/@nix";
    for lines in [
        &[root, bound][..],
        &[root, disk, bound_on_the_disk],
        &[root, disk, bound_on_the_disk, bound_on_the_disk],
        &[root, subvolume, bound_on_the_subvolume],
    ] {
        let found = find_what_is_at("/nix/store", lines);
        assert_eq!(found, MountedThere::ItsOwnFolder, "{lines:?}");
    }
}

#[test]
fn only_the_top_of_a_subvolume_is_a_folder_of_its_own() {
    let root = "33 2 0:30 /@ / rw - btrfs /dev/sda1 rw,subvolid=256,subvol=/@";
    let home = "34 33 0:30 /@home /home rw - btrfs /dev/sda1 rw,subvolid=257,subvol=/@home";
    let own =
        "60 33 0:30 /@pkg /var/cache/pacman/pkg rw - btrfs /dev/sda1 rw,subvolid=258,subvol=/@pkg";
    let inside = "60 33 0:30 /@pkg/inside /var/cache/pacman/pkg rw - btrfs /dev/sda1 rw,subvolid=258,subvol=/@pkg";
    let documents = "60 33 0:30 /@home/zoe/Documents /var/cache/pacman/pkg rw - btrfs /dev/sda1 rw,subvolid=257,subvol=/@home";
    let find = |mount| find_what_is_at(PLACE, &[root, home, mount]);
    assert_eq!(find(own), MountedThere::ItsOwnFolder);
    assert_eq!(
        find(inside),
        MountedThere::AnotherFolder("/@pkg/inside".into())
    );
    assert_eq!(
        find(documents),
        MountedThere::AnotherFolder("/home/zoe/Documents".into())
    );
}

#[test]
fn every_mount_at_one_place_counts() {
    let root = "33 2 259:2 / / rw - ext4 /dev/sda1 rw";
    let documents = "60 33 259:2 /home/zoe /var/cache/pacman/pkg rw - ext4 /dev/sda1 rw";
    let disk = "61 33 8:17 / /var/cache/pacman/pkg rw - ext4 /dev/sdb1 rw";
    for lines in [[root, documents, disk], [root, disk, documents]] {
        let found = find_what_is_at(PLACE, &lines);
        assert_eq!(found, MountedThere::AnotherFolder("/home/zoe".into()));
    }
}
