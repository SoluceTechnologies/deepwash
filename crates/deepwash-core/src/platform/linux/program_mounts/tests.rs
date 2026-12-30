use std::path::Path;

use super::{DevicePlace, MountTable};

const OURS: &[u8] = b"\
33 2 259:2 / / rw - ext4 /dev/disk rw
40 33 259:2 /home/zoe/work /mnt/second rw - ext4 /dev/disk rw
41 33 0:99 / /home/zoe/remote rw - fuse.sshfs server: rw
42 33 0:50 /@home /srv/data rw - btrfs /dev/other rw
";
const OF_A_CONTAINER: &[u8] = b"\
70 60 0:77 / / rw - overlay overlay rw
71 70 259:2 /home/zoe/work/shop /app rw - ext4 /dev/disk rw
72 70 259:2 /home/zoe/work/my\\040site/src /code rw - ext4 /dev/disk rw
73 70 0:78 / /app/cache rw - tmpfs tmpfs rw
";

fn locate(table: &[u8], path: &str) -> DevicePlace {
    MountTable::parse(table).locate(Path::new(path)).unwrap()
}

#[test]
fn a_program_in_a_container_is_found_by_its_place_on_the_disk() {
    let project = locate(OURS, "/home/zoe/work/shop");
    for (shown, is_inside) in [
        ("/app", true),
        ("/app/src/deep", true),
        ("/application", false),
        ("/app/cache", false),
        ("/code", false),
        ("/", false),
    ] {
        let place = locate(OF_A_CONTAINER, shown);
        assert_eq!(project.holds(&place), is_inside, "{shown}");
    }
}

#[test]
fn a_container_that_sees_a_part_of_the_project_only_is_found() {
    let project = locate(OURS, "/home/zoe/work/my site");
    assert!(project.holds(&locate(OF_A_CONTAINER, "/code/deep")));
    let other = locate(OURS, "/home/zoe/work/my site/tests");
    assert!(!other.holds(&locate(OF_A_CONTAINER, "/code/deep")));
}

#[test]
fn a_second_mount_leads_to_the_same_place() {
    let project = locate(OURS, "/home/zoe/work/shop");
    assert_eq!(locate(OURS, "/mnt/second/shop"), project);
    assert!(project.holds(&locate(OURS, "/mnt/second/shop/src")));
    assert!(!project.holds(&locate(OURS, "/mnt/second")));
}

#[test]
fn the_same_path_on_another_disk_is_another_place() {
    let folder = locate(OURS, "/home/zoe/remote");
    assert!(!folder.holds(&locate(OF_A_CONTAINER, "/usr")));
    assert!(!folder.holds(&locate(OURS, "/srv/data/zoe")));
}

#[test]
fn a_table_that_cannot_be_read_locates_nothing() {
    for damaged in ["", "\n", "33 2", "33 2 259:2 /"] {
        let table = MountTable::parse(damaged.as_bytes());
        assert!(table.locate(Path::new("/")).is_none(), "{damaged:?}");
    }
}
