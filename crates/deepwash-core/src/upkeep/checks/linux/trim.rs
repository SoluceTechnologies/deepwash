use std::collections::BTreeSet;
use std::path::Path;

use super::services::WITHOUT_SYSTEMD;
use crate::applications::NotLocal;
use crate::exec::TRIM_TIMER;
use crate::upkeep::answer::{Answer, count_things};
use crate::upkeep::computer::Computer;

const MOUNT_TABLE: &str = "proc/self/mountinfo";
const LARGEST_TABLE: u64 = 10_000_000;
const LONGEST_NUMBER: u64 = 64;
const FILESYSTEMS: [&str; 4] = ["btrfs", "ext4", "f2fs", "xfs"];
const NUMBER_OF_NO_DEVICE: &str = "0:";
const SHARED_BY_THE_DISK: &str = "../";

pub(in crate::upkeep) fn check(computer: &Computer) -> Answer {
    if !computer.is_started_with_systemd() {
        return Answer::does_not_apply(WITHOUT_SYSTEMD);
    }
    let table = computer.root.join(MOUNT_TABLE);
    let table = match computer.local.read_start(&table, LARGEST_TABLE) {
        Ok(table) => String::from_utf8_lossy(&table).into_owned(),
        Err(problem) => return Answer::unknown(format!("The list of mounted disks {problem}")),
    };
    let disks: BTreeSet<Disk> = table
        .lines()
        .filter_map(find_disk_without_discard)
        .collect();
    let mut count = 0;
    for disk in &disks {
        match takes_free_blocks(computer, disk) {
            Ok(true) => count += 1,
            Ok(false) => {}
            Err(problem) => {
                return Answer::unknown(format!("What a disk can do is not known: it {problem}"));
            }
        }
    }
    if count == 0 {
        return Answer::not_needed(
            "Each drive is told at once, or is of a kind that cannot be told",
        );
    }
    judge_timer(computer, count)
}

#[derive(Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Disk<'a> {
    number: &'a str,
    source: &'a str,
}

fn find_disk_without_discard(line: &str) -> Option<Disk<'_>> {
    let (mount, filesystem) = line.split_once(" - ")?;
    let mut fields = filesystem.split(' ');
    let (kind, source, options) = (fields.next()?, fields.next()?, fields.next()?);
    let mut options = options.split(',');
    let is_told_at_once =
        options.any(|option| option == "discard" || option.starts_with("discard="));
    let mut fields = mount.split(' ');
    let number = fields.nth(2)?;
    let is_read_only = fields.nth(2)?.split(',').any(|option| option == "ro");
    let is_fitting = FILESYSTEMS.contains(&kind) && source.starts_with("/dev/");
    let disk = Disk { number, source };
    (is_fitting && !is_told_at_once && !is_read_only).then_some(disk)
}

fn takes_free_blocks(computer: &Computer, disk: &Disk) -> Result<bool, NotLocal> {
    let folder = if disk.number.starts_with(NUMBER_OF_NO_DEVICE) {
        let device = computer.root.join(disk.source.trim_start_matches('/'));
        let device = computer.local.resolve(&device)?;
        let name = device.file_name().unwrap_or_default();
        computer.root.join("sys/class/block").join(name)
    } else {
        computer.root.join("sys/dev/block").join(disk.number)
    };
    let read = |above: &str| read_largest_discard(computer, &folder.join(above));
    match read("") {
        Err(NotLocal::Missing) => read(SHARED_BY_THE_DISK),
        known => known,
    }
}

fn read_largest_discard(computer: &Computer, folder: &Path) -> Result<bool, NotLocal> {
    let file = folder.join("queue/discard_max_bytes");
    let content = computer.local.read_start(&file, LONGEST_NUMBER)?;
    Ok(String::from_utf8_lossy(&content).trim() != "0")
}

fn judge_timer(computer: &Computer, count: usize) -> Answer {
    let answer = match computer.ask(&TRIM_TIMER) {
        Ok(answer) => answer,
        Err(problem) => return problem,
    };
    match answer.trim() {
        "ActiveState=active" => {
            Answer::not_needed("The computer tells its drives by itself (fstrim.timer)")
        }
        "ActiveState=inactive" | "ActiveState=failed" => {
            let disks = count_things(count, "disk", "disks");
            Answer::needed(format!(
                "{disks} can be told which space is free, and no weekly task does it (no timer of systemd)"
            ))
        }
        _ => Answer::unknown(
            "It is not known whether the computer tells its drives by itself (fstrim.timer)",
        ),
    }
}
