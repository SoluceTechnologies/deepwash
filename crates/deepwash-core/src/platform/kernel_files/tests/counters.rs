use tempfile::tempdir;

use super::write_files;
use crate::platform::kernel_files::disk_activity::{list_countable_activity, parse_disk_activity};
use crate::platform::kernel_files::network::parse_network_counters;

const DISKS: &str = "\
 259       0 nvme0n1 100 7 2000 3 200 9 4000 5 0 6 8 0 0 0 0 1 2
 259       1 nvme0n1p1 broken 7 many 3 200 9 4000 5 0 6 8
   8       0 sda 1 2 3
 253       0 dm-0 1 0 10 0 1 0 20 0 0 0 0
";

const CARDS: &str = "\
Inter-|   Receive                                                |  Transmit
 face |bytes    packets errs drop fifo frame compressed multicast|bytes    packets errs
    lo: 50 1 0 0 0 0 0 0 50 1 0 0 0 0 0 0
  eth0:900 1 0 0 0 0 0 0 800 1 0 0 0 0 0 0
  eth1: many 1 0 0 0 0 0 0 800 1 0 0 0 0 0 0
  eth2: 7 1 0
  eth3: 30 1 0 0 0 0 0 0 40 1 0 0 0 0 0 0
";

#[test]
fn a_broken_line_of_proc_loses_one_value_only() {
    let disks = parse_disk_activity(DISKS);
    assert_eq!(disks.len(), 2);
    assert_eq!(disks["nvme0n1"], [2_000 * 512, 4_000 * 512]);
    assert_eq!(disks["dm-0"], [10 * 512, 20 * 512]);

    let cards = parse_network_counters(CARDS, |_| false);
    let cards: Vec<_> = cards
        .iter()
        .map(|card| (card.name.as_str(), card.received, card.sent))
        .collect();
    assert_eq!(
        cards,
        [("lo", 50, 50), ("eth0", 900, 800), ("eth3", 30, 40)]
    );
}

#[test]
fn a_counter_too_large_for_a_disk_does_not_overflow() {
    let text = format!(
        "8 0 sda 1 0 {maximum} 0 1 0 {maximum} 0\n",
        maximum = u64::MAX
    );
    assert_eq!(parse_disk_activity(&text)["sda"], [u64::MAX, u64::MAX]);
}

#[test]
fn a_device_of_a_wide_volume_has_no_activity_of_its_own() {
    let volumes = tempdir().unwrap();
    let devices = [("wide/devices/dm-0", ""), ("wide/devices/sdx", "")];
    write_files(volumes.path(), &devices);
    let activity = list_countable_activity(DISKS, volumes.path());
    assert_eq!(activity.keys().collect::<Vec<_>>(), ["nvme0n1"]);
}

#[test]
fn a_card_with_hardware_is_marked() {
    let cards = parse_network_counters(CARDS, |name| name == "eth0");
    let marked: Vec<_> = cards.iter().filter(|card| card.is_hardware).collect();
    assert_eq!(marked.len(), 1);
    assert_eq!(marked[0].name, "eth0");
}
