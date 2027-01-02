use std::path::{Path, PathBuf};

use rustix::fs::makedev;

use super::{MountLine, list_served_mounts, read_served_mounts};
use crate::platform::metadata;

const ROOT: &str = "30 1 259:2 / / rw shared:1 - ext4 /dev/nvme0n1p2 rw\n";

fn list_places(lines: &str) -> Vec<PathBuf> {
    let served = list_served_mounts(format!("{ROOT}{lines}").as_bytes());
    served.into_iter().map(|mount| mount.place).collect()
}

#[test]
fn servers_are_given_with_their_device() {
    let table = format!("{ROOT}40 30 0:51 /data /home/me/my\\040server rw - nfs4 nas:/export rw\n");
    let served = list_served_mounts(table.as_bytes());
    assert_eq!(served.len(), 1);
    assert_eq!(served[0].place, Path::new("/home/me/my server"));
    assert_eq!(served[0].device, makedev(0, 51));
}

#[test]
fn only_filesystems_whose_files_all_have_the_device_of_the_mount_are_given() {
    for kind in ["nfs", "nfs4", "cifs", "smb3", "9p", "fuse", "fuse.sshfs"] {
        let line = format!("40 30 0:51 / /server rw - {kind} nas rw\n");
        assert_eq!(list_places(&line), [Path::new("/server")], "{kind}");
    }
    for kind in ["ext4", "btrfs", "overlay", "ceph", "autofs", "fuseblk"] {
        let line = format!("40 30 0:51 / /server rw - {kind} nas rw\n");
        assert!(list_places(&line).is_empty(), "{kind}");
    }
}

#[test]
fn a_server_that_another_mount_covers_is_not_given() {
    let server = "40 30 0:51 / /home/me/server rw - nfs4 nas:/ rw\n";
    for cover in [
        "41 40 259:3 / /home/me/server rw - ext4 /dev/sda1 rw\n",
        "41 30 259:3 / /home/me rw - ext4 /dev/sda1 rw\n",
    ] {
        assert!(list_places(&format!("{server}{cover}")).is_empty());
    }
    let beneath = "40 42 0:51 / /server rw - nfs4 nas:/ rw\n\
                   42 30 0:52 / /server rw - nfs4 other:/ rw\n";
    let served = list_served_mounts(format!("{ROOT}{beneath}").as_bytes());
    let devices: Vec<u64> = served.iter().map(|mount| mount.device).collect();
    assert_eq!(devices, [makedev(0, 51)]);
}

#[test]
fn another_mount_at_the_same_place_is_not_the_same() {
    let list = |line: &str| list_served_mounts(format!("{ROOT}{line}").as_bytes());
    let first = list("40 30 0:51 /data /server rw - nfs4 nas:/ rw\n");
    assert_eq!(first, list("40 30 0:51 /data /server ro - nfs4 nas:/ ro\n"));
    for other in [
        "41 30 0:51 /data /server rw - nfs4 nas:/ rw\n",
        "40 30 0:52 /data /server rw - nfs4 nas:/ rw\n",
        "40 30 0:51 /other /server rw - nfs4 nas:/ rw\n",
    ] {
        assert_ne!(first, list(other), "{other}");
    }
}

#[test]
fn the_device_of_the_table_is_the_one_that_files_give() {
    let table = std::fs::read("/proc/self/mountinfo").unwrap();
    let lines = table.split(|byte| *byte == b'\n');
    let lines: Vec<MountLine> = lines.filter_map(MountLine::parse).collect();
    let mut compared = 0;
    for place in ["/proc", "/sys", "/dev", "/dev/shm", "/run"] {
        let place = Path::new(place);
        let Some(line) = lines.iter().rfind(|line| line.place == place) else {
            continue;
        };
        if let Ok(found) = metadata(place) {
            assert_eq!(found.identity.volume, line.device, "{}", place.display());
            compared += 1;
        }
    }
    assert!(compared > 0);
}

#[test]
fn the_servers_of_this_computer_give_the_device_of_the_table() {
    if std::env::var_os("DEEPWASH_TEST_RUN_ALL").is_none() {
        eprintln!("NOT RUN: it asks the servers of this computer. CI sets DEEPWASH_TEST_RUN_ALL");
        return;
    }
    let served = read_served_mounts().unwrap();
    let answers = served
        .iter()
        .filter_map(|mount| Some((mount, metadata(&mount.place).ok()?)));
    let mut compared = 0;
    for (mount, found) in answers {
        assert_eq!(found.identity.volume, mount.device, "{mount:?}");
        compared += 1;
    }
    if compared == 0 {
        eprintln!("NOT RUN: no server of this computer answers");
    }
}
