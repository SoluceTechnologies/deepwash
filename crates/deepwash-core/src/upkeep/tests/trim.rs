use super::computer::{
    TestComputer, assert_does_not_apply, assert_needed, assert_not_needed, assert_unknown,
};
use crate::exec::TRIM_TIMER;
use crate::upkeep::Need;
use crate::upkeep::checks::linux::{dns, trim};

const ROOT_DISK: &str = "31 1 259:2 / / rw,relatime shared:1 - ext4 /dev/root rw,errors=remount-ro\n\
    35 31 0:50 / /srv/team rw shared:9 - nfs4 acme:/team rw\n\
    36 31 7:1 / /snap/acme/1 ro shared:3 - squashfs /dev/loop1 ro\n";

fn start(table: &str, largest: &str) -> TestComputer {
    let computer = TestComputer::with_systemd();
    computer.write("proc/self/mountinfo", table);
    computer.write("sys/devices/acme0/acme0p2/partition", "2\n");
    computer.write("sys/devices/acme0/queue/discard_max_bytes", largest);
    computer.link("sys/dev/block/259:2", "../../devices/acme0/acme0p2");
    computer
}

#[test]
fn a_drive_that_nobody_tells_is_needed() {
    let mut computer = start(ROOT_DISK, "2199023255040\n");
    computer.answer(&TRIM_TIMER, "ActiveState=inactive\n");
    let answer = computer.check(trim::check);
    let why =
        "1 disk can be told which space is free, and no weekly task does it (no timer of systemd)";
    assert_eq!(answer.need, Need::Needed(why.into()));
}

#[test]
fn a_filesystem_without_a_device_number_is_found_by_its_device() {
    let on_btrfs = ROOT_DISK.replace("259:2", "0:31");
    let on_btrfs = on_btrfs.replace("ext4 /dev/root", "btrfs /dev/mapper/acme");
    let mut computer = start(&on_btrfs, "2199023255040\n");
    computer.answer(&TRIM_TIMER, "ActiveState=inactive\n");
    assert_unknown(&computer.check(trim::check));
    computer.write("dev/acme0p2", "");
    computer.link("dev/mapper/acme", "../acme0p2");
    computer.link("sys/class/block/acme0p2", "../../devices/acme0/acme0p2");
    assert_needed(&computer.check(trim::check), &[]);
}

#[test]
fn a_timer_that_runs_is_enough() {
    let mut computer = start(ROOT_DISK, "2199023255040\n");
    computer.answer(&TRIM_TIMER, "ActiveState=active\n");
    assert_not_needed(&computer.check(trim::check));
}

#[test]
fn a_drive_that_takes_no_such_message_or_gets_it_at_once_needs_nothing() {
    let at_once = ROOT_DISK.replace("rw,errors", "rw,discard,errors");
    let in_groups = at_once.replace("discard", "discard=async");
    let read_only = ROOT_DISK.replace(" / / rw,", " / / ro,");
    for (table, largest) in [
        (ROOT_DISK, "0\n"),
        (at_once.as_str(), "2199023255040\n"),
        (in_groups.as_str(), "2199023255040\n"),
        (read_only.as_str(), "2199023255040\n"),
    ] {
        let mut computer = start(table, largest);
        computer.answer(&TRIM_TIMER, "ActiveState=inactive\n");
        assert_not_needed(&computer.check(trim::check));
    }
}

#[test]
fn what_is_not_told_about_a_drive_or_its_timer_is_unknown() {
    let mut without_answer = start(ROOT_DISK, "2199023255040\n");
    without_answer.answer(&TRIM_TIMER, "");
    let mut failing = start(ROOT_DISK, "2199023255040\n");
    failing.fail(&TRIM_TIMER);
    let other_disk = ROOT_DISK.replace("259:2", "259:9");
    let without_drive = start(&other_disk, "2199023255040\n");
    for computer in [without_answer, failing, without_drive] {
        assert_unknown(&computer.check(trim::check));
    }
    assert_does_not_apply(&TestComputer::new().check(trim::check));
}

#[test]
fn the_cache_of_names_is_only_offered_where_it_runs() {
    let computer = TestComputer::new();
    assert_does_not_apply(&computer.check(dns::check));
    computer.make_folder("run/systemd/resolve");
    assert_eq!(computer.check(dns::check).need, Need::OnRequest);
}
