use std::env::current_exe;
use std::hint::spin_loop;
use std::io::{Write, stderr};
use std::time::{Duration, Instant};

use deepwash_core::metrics::{Percent, ProgramUse, Sampler, Snapshot};
use deepwash_core::model::CancelToken;

const INTERVAL: Duration = Duration::from_secs(1);
const SHOWN_PROGRAMS: usize = 5;

fn keep_one_core_busy(duration: Duration) {
    let start = Instant::now();
    while start.elapsed() < duration {
        spin_loop();
    }
}

fn check_program_shares(snapshot: &Snapshot) {
    let core_count = snapshot.processor.cores.len() as f64;
    let one_core = 100.0 / core_count;
    let programs = snapshot.programs.as_deref().unwrap_or_default();
    let share = |program: &ProgramUse| program.processor.map_or(0.0, Percent::value);
    let total: f64 = programs.iter().map(share).sum();
    assert!(total < 200.0, "all programs together use {total} %");
    let own_file = current_exe().unwrap();
    let own_name = own_file.file_stem().unwrap().to_string_lossy();
    let own = programs.iter().find(|program| program.name == own_name);
    let own = share(own.unwrap());
    let expected = one_core * 0.05..one_core * 1.5;
    assert!(expected.contains(&own), "{own} is not in {expected:?}");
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
    keep_one_core_busy(INTERVAL);
    let start = Instant::now();
    let snapshot = sampler.sample(&CancelToken::new());
    let duration = start.elapsed();
    show(&snapshot, duration);

    assert!(snapshot.memory.total.unwrap() > 0);
    assert!(snapshot.processor.total.is_some());
    assert!(!snapshot.processor.cores.is_empty());
    assert!(!snapshot.disks.is_empty());
    assert!(!snapshot.programs.as_ref().unwrap().is_empty());
    check_program_shares(&snapshot);
    for disk in &snapshot.disks {
        assert!(disk.free <= disk.total, "{disk:?}");
        assert!(!disk.is_remote || disk.total.is_none(), "{disk:?}");
    }
    let has_disk_rate = snapshot.disks.iter().any(|disk| disk.read.is_some());
    let has_a_rate = has_disk_rate || snapshot.network.is_some();
    assert!(has_a_rate || !cfg!(target_os = "linux"));
    for missing in &snapshot.missing {
        assert!(!missing.why.is_empty());
    }
}
