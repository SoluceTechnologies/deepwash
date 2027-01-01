use deepwash_core::metrics::{DiskUse, Graphics, Memory, Part, Percent, Processor, Snapshot};
use deepwash_core::model::Size;
use deepwash_core::sanitize::clean_text;
use deepwash_core::units::format_size;

use super::{Measure, Reading, say_percent};
use crate::out::words::{say_count, say_rate};

const TRAFFIC: &str = "Traffic";
const MOST_WITH_SOMETHING_LEFT: f64 = 99.0;

pub fn describe_processor(processor: &Processor, snapshot: &Snapshot) -> Measure {
    let busiest = processor.cores.iter().copied();
    let busiest = busiest.max_by(|one, other| one.value().total_cmp(&other.value()));
    let cores = busiest.map(|busiest| {
        let count = say_count(processor.cores.len(), "core");
        format!("{count}, the busiest at {}", say_percent(busiest))
    });
    let load = processor
        .load
        .map(|[minute, five, fifteen]| format!("load {minute:.2}, {five:.2}, {fifteen:.2}"));
    let reading = Reading::of_rate(processor.total, snapshot);
    Measure::new(Part::Processor, "In use", reading).with_facts([cores, load])
}

pub fn describe_graphics(card: &Graphics) -> Measure {
    let reading = card.busy.map_or(Reading::NotAvailable, Reading::Share);
    let name = clean_text(card.name.as_ref());
    let memory = card.memory_used.zip(card.memory_total);
    let memory = memory.map(|(used, total)| say_part(used, total, "used"));
    Measure::new(Part::Graphics, "Graphics", reading).with_facts([Some(name), memory])
}

pub fn describe_memory(memory: &Memory) -> Measure {
    let available = memory.available.zip(memory.total);
    let reading = match (available, memory.used) {
        (Some((available, total)), _) => find_used_share(available, total),
        (None, Some(used)) => memory.total.and_then(|total| Percent::of(used, total)),
        (None, None) => None,
    };
    let available = available.map(|(part, total)| say_part(part, total, "available"));
    let used = memory.used.zip(memory.total);
    let used = used.map(|(part, total)| say_part(part, total, "used"));
    let reading = reading.map_or(Reading::NotAvailable, Reading::Share);
    Measure::new(Part::Memory, "In use", reading).with_facts([available.or(used)])
}

pub fn describe_swap(memory: &Memory) -> Option<Measure> {
    let (used, total) = memory.swap_used.zip(memory.swap_total)?;
    let share = Percent::of(used, total).filter(|_| total > 0)?;
    let swap = Measure::new(Part::Swap, "Swap", Reading::Share(share));
    Some(swap.with_facts([Some(say_part(used, total, "used"))]))
}

pub fn describe_disk(disk: &DiskUse) -> Measure {
    let place = clean_text(disk.place.as_os_str());
    if disk.is_remote {
        return Measure::new(Part::Disks, place, Reading::NotAsked);
    }
    let space = disk.free.zip(disk.total);
    let used = space.and_then(|(free, total)| find_used_share(free, total));
    let space = space.map(|(free, total)| say_part(free, total, "free"));
    let read = disk.read.map(|rate| format!("read {}", say_rate(rate)));
    let written = disk.written;
    let written = written.map(|rate| format!("written {}", say_rate(rate)));
    let reading = used.map_or(Reading::NotAvailable, Reading::Share);
    Measure::new(Part::Disks, place, reading).with_facts([space, read, written])
}

pub fn describe_network(snapshot: &Snapshot) -> Vec<Measure> {
    let Some(rates) = snapshot.network else {
        let gap = Reading::explain_gap(snapshot);
        return vec![Measure::new(Part::Network, TRAFFIC, gap)];
    };
    [("Received", rates.received), ("Sent", rates.sent)]
        .map(|(label, rate)| {
            let rate = Reading::Value(say_rate(rate));
            Measure::new(Part::Network, label, rate)
        })
        .into()
}

fn find_used_share(left: u64, total: u64) -> Option<Percent> {
    let share_left = Percent::of(left, total)?.value().floor();
    let most = if left > 0 {
        MOST_WITH_SOMETHING_LEFT
    } else {
        100.0
    };
    Percent::new((100.0 - share_left).min(most))
}

fn say_part(part: u64, whole: u64, state: &str) -> String {
    let [part, whole] = [part, whole].map(|bytes| format_size(Size::Exact(bytes)));
    format!("{part} {state} of {whole}")
}
