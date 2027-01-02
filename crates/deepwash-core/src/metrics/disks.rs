use std::collections::{HashMap, HashSet};
use std::io;
use std::path::Path;
use std::time::Duration;

use super::rates::Counters;
use super::snapshot::{DiskUse, Missing, Part, Rate};
use crate::platform::{DiskList, DiskMount, Space, measure_space, read_disk_activity, read_disks};
use crate::sanitize::clean_text;

#[derive(Default)]
pub(super) struct DiskReader {
    read: Counters<String>,
    written: Counters<String>,
}

impl DiskReader {
    pub fn read(&mut self, gap: Option<Duration>, missing: &mut Vec<Missing>) -> Vec<DiskUse> {
        let list = read_disks().unwrap_or_else(|error| {
            let why = format!("The list of mounted disks cannot be read: {error}");
            missing.push(Missing::new(Part::Disks, why));
            DiskList {
                disks: Vec::new(),
                is_whole: true,
            }
        });
        if !list.is_whole {
            let why = "A volume cannot be read, so a disk may be missing from the list";
            missing.push(Missing::new(Part::Disks, why));
        }
        let disks = describe_disks(list.disks, measure_space, missing);
        match read_disk_activity() {
            Ok(activity) => self.add_activity(disks, activity, gap, missing),
            Err(why) => {
                missing.push(Missing::new(Part::DiskActivity, why));
                self.add_activity(disks, HashMap::new(), None, &mut Vec::new())
            }
        }
    }

    pub fn add_activity(
        &mut self,
        disks: Vec<(String, DiskUse)>,
        activity: HashMap<String, [u64; 2]>,
        gap: Option<Duration>,
        missing: &mut Vec<Missing>,
    ) -> Vec<DiskUse> {
        for (disk, used) in &disks {
            if !used.is_remote && !activity.contains_key(disk) {
                let place = clean_text(used.place.as_os_str());
                let why = format!("No count covers everything that '{place}' reads and writes");
                missing.push(Missing::new(Part::DiskActivity, why));
            }
        }
        let take = |direction: usize| {
            let counters = activity.iter();
            counters
                .map(|(disk, counts)| (disk.clone(), counts[direction]))
                .collect()
        };
        let read = self.read.advance(take(0), gap);
        let written = self.written.advance(take(1), gap);
        let find = |rates: &HashMap<String, Option<f64>>, disk: &str| {
            let rate = rates.get(disk).copied().flatten()?;
            Some(Rate::from_measure(rate))
        };
        let complete = |(disk, used): (String, DiskUse)| DiskUse {
            read: find(&read, &disk),
            written: find(&written, &disk),
            ..used
        };
        disks.into_iter().map(complete).collect()
    }
}

pub(super) fn describe_disks(
    mounts: Vec<DiskMount>,
    ask: impl Fn(&Path) -> io::Result<Space>,
    missing: &mut Vec<Missing>,
) -> Vec<(String, DiskUse)> {
    let mounts = keep_one_place_for_each_disk(mounts).into_iter();
    mounts
        .map(|mount| {
            let space = find_space(&mount, &ask)
                .map_err(|reason| missing.push(reason))
                .ok();
            let used = DiskUse {
                place: mount.place,
                total: space.as_ref().map(|space| space.total),
                free: space.as_ref().map(|space| space.free),
                is_remote: mount.is_remote,
                read: None,
                written: None,
            };
            (mount.disk, used)
        })
        .collect()
}

fn keep_one_place_for_each_disk(mut mounts: Vec<DiskMount>) -> Vec<DiskMount> {
    mounts.sort_by_cached_key(|mount| {
        let depth = mount.place.components().count();
        (mount.is_remote, depth, mount.place.clone())
    });
    let mut known = HashSet::new();
    mounts.retain(|mount| known.insert(mount.disk.clone()));
    mounts
}

fn find_space(
    mount: &DiskMount,
    ask: impl Fn(&Path) -> io::Result<Space>,
) -> Result<Space, Missing> {
    let place = clean_text(mount.place.as_os_str());
    if mount.is_remote {
        let why = format!("'{place}' is on a server, which is never asked: it may not answer");
        return Err(Missing::without_failure(Part::Disks, why));
    }
    let why = match ask(&mount.place) {
        Ok(space) if space.total > 0 => return Ok(space),
        Ok(_) => format!("'{place}' does not tell its size"),
        Err(error) => format!("The size of '{place}' cannot be read: {error}"),
    };
    Err(Missing::new(Part::Disks, why))
}
