use std::io::{Write, stderr};
use std::thread::sleep;
use std::time::{Duration, Instant};

use deepwash_core::metrics::{Percent, Sampler, Snapshot};
use deepwash_core::model::CancelToken;

const INTERVAL: Duration = Duration::from_secs(1);
const SHOWN_PROGRAMS: usize = 5;

fn list_percentages(snapshot: &Snapshot) -> Vec<Percent> {
    let programs = snapshot.programs.iter().flatten();
    let battery = snapshot.battery.iter();
    snapshot
        .processor
        .total
        .into_iter()
        .chain(snapshot.processor.cores.iter().copied())
        .chain(programs.filter_map(|program| program.processor))
        .chain(snapshot.graphics.iter().filter_map(|card| card.busy))
        .chain(
            battery
                .flat_map(|battery| [battery.charge, battery.capacity_left])
                .flatten(),
        )
        .collect()
}

fn show(snapshot: &Snapshot, duration: Duration) {
    let programs = snapshot.programs.as_deref().unwrap_or_default();
    let most_busy = &programs[..programs.len().min(SHOWN_PROGRAMS)];
    let parts = [
        format!("A sample of this computer took {duration:?}"),
        format!("{:?}", snapshot.uptime),
        format!("{:?}", snapshot.processor),
        format!("{:?}", snapshot.memory),
        format!("{:#?}", snapshot.disks),
        format!("{:?}", snapshot.network),
        format!("{:?}", snapshot.graphics),
        format!("{:#?}", snapshot.sensors),
        format!("{:?}", snapshot.battery),
        format!("{} applications: {most_busy:#?}", programs.len()),
        format!("{:#?}", snapshot.missing),
    ];
    let _ = writeln!(stderr(), "{}", parts.join("\n"));
}

#[test]
fn two_samples_of_this_computer_hold_what_must_always_hold() {
    let mut sampler = Sampler::new(INTERVAL);
    let first = sampler.sample(&CancelToken::new());
    assert_eq!(first.processor.total, None);
    sleep(INTERVAL);
    let start = Instant::now();
    let snapshot = sampler.sample(&CancelToken::new());
    let duration = start.elapsed();
    show(&snapshot, duration);

    assert!(snapshot.memory.total.unwrap() > 0);
    assert!(snapshot.processor.total.is_some());
    assert!(!snapshot.processor.cores.is_empty());
    assert!(!snapshot.disks.is_empty());
    assert!(!snapshot.programs.as_ref().unwrap().is_empty());
    for percentage in list_percentages(&snapshot) {
        assert!((0.0..=100.0).contains(&percentage.value()));
    }
    for disk in &snapshot.disks {
        assert!(disk.free <= disk.total, "{disk:?}");
        assert!(!disk.is_remote || disk.total.is_none(), "{disk:?}");
    }
    for missing in &snapshot.missing {
        assert!(!missing.why.is_empty());
    }
}
