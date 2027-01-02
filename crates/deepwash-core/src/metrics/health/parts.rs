use super::load::RecentLoad;
use super::rules::{Measure, SAMPLES_IN_A_ROW, SMALLEST_JUDGED_DISK, find_points};
use super::{Penalty, Verdict};
use crate::metrics::{DiskUse, Memory, Part, Percent, Snapshot};
use crate::model::Size;
use crate::sanitize::clean_text;
use crate::units::format_size;

impl Verdict {
    fn from_known(penalty: Option<Penalty>) -> Self {
        Self {
            penalty,
            is_sure: true,
        }
    }
}

fn judge_share(
    part: Part,
    measure: Measure,
    share: f64,
    explain: impl Fn(String) -> String,
) -> Verdict {
    Verdict::from_known(find_points(measure, share).map(|points| Penalty {
        part,
        subject: None,
        points,
        text: explain(write_share(share)),
    }))
}

pub fn write_share(share: f64) -> String {
    if share > 0.0 && share < 1.0 {
        return "less than 1 %".into();
    }
    format!("{} %", share.floor())
}

pub fn judge_disks(snapshot: &Snapshot) -> Verdict {
    let disks = snapshot.disks.iter();
    let local: Vec<&DiskUse> = disks.filter(|disk| !disk.is_remote).collect();
    let sizes = local.iter().filter_map(|disk| {
        let (total, free) = disk.total.zip(disk.free)?;
        Some((*disk, total, free))
    });
    let known_count = sizes.clone().count();
    let penalties = sizes
        .filter(|(_, total, _)| *total >= SMALLEST_JUDGED_DISK)
        .filter_map(|(disk, total, free)| {
            let share = Percent::of(free, total)?.value();
            Some((share, judge_disk(disk, free, share)?))
        });
    let worst = penalties.max_by(|(share, one), (other_share, other)| {
        let by_points = one.points.cmp(&other.points);
        by_points.then_with(|| other_share.total_cmp(share))
    });
    Verdict {
        penalty: worst.map(|(_, penalty)| penalty),
        is_sure: known_count > 0 && known_count == local.len() && !snapshot.has_failed(Part::Disks),
    }
}

fn judge_disk(disk: &DiskUse, free: u64, share: f64) -> Option<Penalty> {
    let name = clean_text(disk.place.as_os_str());
    let (points, text) = if let Some(points) = find_points(Measure::FreeBytesOfDisk, free as f64) {
        let free = format_size(Size::Exact(free));
        (points, format!("the disk '{name}' has only {free} free"))
    } else {
        let points = find_points(Measure::FreeShareOfDisk, share)?;
        let free = write_share(share);
        (points, format!("the disk '{name}' has {free} free"))
    };
    Some(Penalty {
        part: Part::Disks,
        subject: Some(name),
        points,
        text,
    })
}

pub fn judge_memory(memory: &Memory) -> Verdict {
    let Some(available) = find_available_share(memory) else {
        return Verdict::default();
    };
    judge_share(
        Part::Memory,
        Measure::AvailableShareOfMemory,
        available,
        |share| format!("{share} of the memory is available"),
    )
}

pub fn judge_swap(memory: &Memory) -> Verdict {
    let is_memory_short = find_available_share(memory)
        .map(|share| find_points(Measure::AvailableShareOfMemory, share).is_some());
    if is_memory_short == Some(false) || memory.swap_total == Some(0) {
        return Verdict::from_known(None);
    }
    let used = memory.swap_used.zip(memory.swap_total);
    let used = used.and_then(|(used, total)| Percent::of(used, total));
    let (Some(_), Some(used)) = (is_memory_short, used) else {
        return Verdict::default();
    };
    judge_share(
        Part::Swap,
        Measure::UsedShareOfSwap,
        used.value(),
        |share| format!("{share} of the swap is used while memory is short"),
    )
}

fn find_available_share(memory: &Memory) -> Option<f64> {
    let (available, total) = memory.available.zip(memory.total)?;
    Percent::of(available, total).map(Percent::value)
}

pub fn judge_processor(recent: &RecentLoad) -> Verdict {
    let Some(lowest) = recent.find_lowest() else {
        return Verdict::default();
    };
    let verdict = judge_share(Part::Processor, Measure::UseOfProcessor, lowest, |share| {
        format!("the processor was at least {share} busy in the last {SAMPLES_IN_A_ROW} samples")
    });
    if verdict.penalty.is_some() && !recent.is_complete() {
        return Verdict::default();
    }
    verdict
}

pub fn judge_sensors(snapshot: &Snapshot) -> Verdict {
    let temperatures = &snapshot.sensors.temperatures;
    let limited = temperatures.iter().filter_map(|sensor| {
        let limit = sensor.critical?;
        Some((sensor, limit, sensor.celsius - limit))
    });
    let hottest = limited.max_by(|(_, _, one), (_, _, other)| one.total_cmp(other));
    let Some((sensor, limit, excess)) = hottest else {
        let mut missing = snapshot.missing.iter();
        let is_left_alone = missing.any(|missing| missing.what == Part::Temperatures)
            && !snapshot.has_failed(Part::Temperatures);
        return Verdict {
            penalty: None,
            is_sure: temperatures.is_empty() && is_left_alone,
        };
    };
    let points = find_points(Measure::DegreesAboveLimit, excess);
    let penalty = points.map(|points| {
        let name = clean_text(sensor.name.as_ref());
        let (celsius, limit) = write_apart(sensor.celsius, limit);
        let text =
            format!("the sensor '{name}' is at {celsius} degrees, above its limit of {limit}");
        Penalty {
            part: Part::Temperatures,
            subject: Some(name),
            points,
            text,
        }
    });
    Verdict {
        penalty,
        is_sure: !snapshot.has_failed(Part::Temperatures),
    }
}

pub fn write_apart(one: f64, other: f64) -> (String, String) {
    const MOST_DECIMALS: usize = 2;
    let write = |decimals: usize| (format!("{one:.decimals$}"), format!("{other:.decimals$}"));
    let fewer = (0..MOST_DECIMALS).map(write);
    let mut different = fewer.filter(|(one, other)| one != other);
    different.next().unwrap_or_else(|| write(MOST_DECIMALS))
}

pub fn judge_battery(snapshot: &Snapshot) -> Verdict {
    let Some(battery) = &snapshot.battery else {
        return Verdict {
            penalty: None,
            is_sure: !snapshot.has_failed(Part::Battery),
        };
    };
    let Some(left) = battery.capacity_left else {
        return Verdict::default();
    };
    let verdict = judge_share(
        Part::Battery,
        Measure::CapacityLeftInBattery,
        left.value(),
        |share| format!("the battery holds {share} of its first capacity"),
    );
    Verdict {
        is_sure: !battery.has_unread_cell,
        ..verdict
    }
}
