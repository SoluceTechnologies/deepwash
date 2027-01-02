use super::{MountedVolume, choose_disks};

fn volume(place: &str, source: &str) -> MountedVolume {
    MountedVolume {
        place: place.into(),
        source: source.into(),
        is_remote: false,
        is_read_only: false,
        is_hidden_from_people: false,
        is_mounted_when_needed: false,
    }
}

fn choose(volumes: &[MountedVolume]) -> Vec<(String, bool)> {
    let disks = choose_disks(volumes).into_iter();
    disks
        .map(|disk| (disk.place.to_str().unwrap().to_string(), disk.is_remote))
        .collect()
}

#[test]
fn the_root_is_listed_although_it_is_read_only() {
    let mut root = volume("/", "/dev/disk3s1s1");
    root.is_read_only = true;
    let mut image = volume("/Volumes/Installer", "/dev/disk4s1");
    image.is_read_only = true;
    assert_eq!(choose(&[root, image]), [("/".to_string(), false)]);
}

#[test]
fn volumes_hidden_from_people_and_system_folders_are_left_out() {
    let mut data = volume("/System/Volumes/Data", "/dev/disk3s5");
    data.is_hidden_from_people = true;
    let devices = volume("/dev", "devfs");
    let stick = volume("/Volumes/Stick", "/dev/disk5s1");
    let expected = [("/Volumes/Stick".to_string(), false)];
    assert_eq!(choose(&[data, devices, stick]), expected);
}

#[test]
fn a_server_is_listed_and_a_place_mounted_when_needed_is_not() {
    let mut server = volume("/Volumes/Share", "//user@server/share");
    server.is_remote = true;
    let mut needed = volume("/home", "map auto_home");
    needed.is_remote = true;
    needed.is_mounted_when_needed = true;
    let local = volume("/home/disk", "/dev/disk6s1");
    let expected = [
        ("/Volumes/Share".to_string(), true),
        ("/home/disk".to_string(), false),
    ];
    assert_eq!(choose(&[server, needed, local]), expected);
}

#[test]
fn a_disk_below_a_server_counts_as_remote() {
    let mut server = volume("/Volumes/Share", "server:/share");
    server.is_remote = true;
    let below = volume("/Volumes/Share/disk", "/dev/disk7s1");
    let beside = volume("/Volumes/Shared", "/dev/disk8s1");
    let expected = [
        ("/Volumes/Share".to_string(), true),
        ("/Volumes/Share/disk".to_string(), true),
        ("/Volumes/Shared".to_string(), false),
    ];
    assert_eq!(choose(&[server, below, beside]), expected);
}
