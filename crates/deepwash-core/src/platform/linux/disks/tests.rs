use std::path::{Path, PathBuf};

use super::list_disks;
use crate::platform::DiskMount;

fn follow(link: &Path) -> Option<PathBuf> {
    (link == Path::new("/dev/mapper/group-root")).then(|| "../dm-0".into())
}

fn list(table: &str) -> Vec<(String, String, bool)> {
    let describe = |mount: DiskMount| {
        let place = mount.place.to_str().unwrap().to_string();
        (place, mount.disk, mount.is_remote)
    };
    let disks = list_disks(table.as_bytes(), follow);
    disks.into_iter().map(describe).collect()
}

fn expect(rows: &[(&str, &str, bool)]) -> Vec<(String, String, bool)> {
    let rows = rows.iter();
    rows.map(|(place, disk, is_remote)| (place.to_string(), disk.to_string(), *is_remote))
        .collect()
}

#[test]
fn disks_and_servers_are_listed_and_the_rest_is_not() {
    let table = "\
1 0 253:0 / / rw - ext4 /dev/mapper/group-root rw
2 1 0:5 / /proc rw - proc proc rw
3 1 0:6 / /tmp rw - tmpfs tmpfs rw
4 1 7:0 / /snap/tool/1 ro,nodev - squashfs /dev/loop0 ro
5 1 8:17 / /media/user/my\\040stick rw - fuseblk /dev/sdb1 rw
6 1 0:40 / /work/server rw - nfs4 server:/export rw
7 1 0:41 / /work/far rw - fuse.sshfs user@server:/data rw
8 1 0:42 / /run/user/1000/doc rw - fuse.portal portal rw
9 1 0:43 / /net rw - autofs systemd-1 rw
10 1 0:44 / /pool/home rw - zfs pool/home rw
";
    let expected = expect(&[
        ("/", "dm-0", false),
        ("/media/user/my stick", "sdb1", false),
        ("/pool/home", "pool", false),
        ("/work/far", "user@server:/data", true),
        ("/work/server", "server:/export", true),
    ]);
    assert_eq!(list(table), expected);
}

#[test]
fn a_disk_behind_a_server_is_never_asked() {
    let table = "\
1 0 8:1 / / rw - ext4 /dev/sda1 rw
2 1 0:40 / /home rw - nfs4 server:/home rw
3 2 8:17 / /home/user/stick rw - ext4 /dev/sdb1 rw
4 1 0:41 / /data rw - fuse.madeup madeup rw
5 4 8:33 / /data/disk rw - ext4 /dev/sdc1 rw
6 1 8:49 / /homes rw - ext4 /dev/sdd1 rw
";
    let expected = expect(&[
        ("/", "sda1", false),
        ("/data/disk", "sdc1", true),
        ("/home", "server:/home", true),
        ("/home/user/stick", "sdb1", true),
        ("/homes", "sdd1", false),
    ]);
    assert_eq!(list(table), expected);
}

#[test]
fn a_disk_that_is_mounted_when_it_is_needed_is_still_asked() {
    let table = "\
1 0 8:1 / / rw - ext4 /dev/sda1 rw
2 1 0:40 / /boot rw - autofs systemd-1 rw
3 2 8:2 / /boot rw - vfat /dev/sda2 rw
";
    let expected = expect(&[("/", "sda1", false), ("/boot", "sda2", false)]);
    assert_eq!(list(table), expected);
}

#[test]
fn a_disk_hidden_by_a_later_mount_is_left_out() {
    let table = "\
1 0 8:1 / / rw - ext4 /dev/sda1 rw
2 1 8:2 / /data rw - ext4 /dev/sda2 rw
3 2 0:40 / /data rw - autofs servers rw
4 1 8:3 / /work rw - ext4 /dev/sda3 rw
5 4 0:41 / /work rw - nfs4 server:/work rw
";
    let expected = expect(&[("/", "sda1", false), ("/work", "server:/work", true)]);
    assert_eq!(list(table), expected);
}

#[test]
fn a_disk_below_a_hidden_folder_is_left_out() {
    let table = "\
1 1 8:1 / / rw - ext4 /dev/sda1 rw
2 1 8:2 / /data/old rw - ext4 /dev/sda2 rw
3 2 8:3 / /data/old/deep rw - ext4 /dev/sda3 rw
4 1 8:4 / /data rw - ext4 /dev/sda4 rw
5 4 8:5 / /data/new rw - ext4 /dev/sda5 rw
6 1 8:6 / /database rw - ext4 /dev/sda6 rw
";
    let expected = expect(&[
        ("/", "sda1", false),
        ("/data", "sda4", false),
        ("/data/new", "sda5", false),
        ("/database", "sda6", false),
    ]);
    assert_eq!(list(table), expected);
}

#[test]
fn a_hidden_disk_is_left_out_when_the_root_is_not_in_the_table() {
    let table = "\
2 99 8:2 / /data/old rw - ext4 /dev/sda2 rw
4 99 8:4 / /data rw - ext4 /dev/sda4 rw
5 99 8:5 / /work rw - ext4 /dev/sda5 rw
";
    let expected = expect(&[("/data", "sda4", false), ("/work", "sda5", false)]);
    assert_eq!(list(table), expected);
}

#[test]
fn what_was_mounted_below_a_covered_disk_is_left_out() {
    let table = "\
1 1 8:1 / / rw - ext4 /dev/sda1 rw
2 1 8:2 / /data rw - ext4 /dev/sda2 rw
3 2 8:3 / /data/inside rw - ext4 /dev/sda3 rw
4 2 8:4 / /data rw - ext4 /dev/sda4 rw
5 4 8:5 / /data/new rw - ext4 /dev/sda5 rw
";
    let expected = expect(&[
        ("/", "sda1", false),
        ("/data", "sda4", false),
        ("/data/new", "sda5", false),
    ]);
    assert_eq!(list(table), expected);
}

#[test]
fn a_disk_over_a_server_is_asked() {
    let table = "\
1 0 8:1 / / rw - ext4 /dev/sda1 rw
2 1 0:40 / /data rw - nfs4 server:/data rw
3 2 8:2 / /data rw - ext4 /dev/sda2 rw
";
    let expected = expect(&[("/", "sda1", false), ("/data", "sda2", false)]);
    assert_eq!(list(table), expected);
}

#[test]
fn identifiers_that_turn_in_a_circle_end() {
    let table = "\
1 2 8:1 / / rw - ext4 /dev/sda1 rw
2 1 8:2 / /data rw - ext4 /dev/sda2 rw
";
    assert_eq!(list(table).len(), 2);
}

#[test]
fn a_broken_line_loses_one_disk_only() {
    let table = "\
1 0 8:1 / / rw - ext4 /dev/sda1 rw
2 1 8:2 / /broken
3 1 8:3 / /data rw - ext4 /dev/sda3 rw
";
    let expected = expect(&[("/", "sda1", false), ("/data", "sda3", false)]);
    assert_eq!(list(table), expected);
}

#[test]
fn the_root_of_a_container_is_listed() {
    let table = "1 0 0:90 / / rw - overlay overlay rw,lowerdir=/layers\n";
    assert_eq!(list(table), expect(&[("/", "overlay", false)]));
}
