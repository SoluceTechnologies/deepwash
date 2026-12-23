use std::io;
use std::path::Path;
use std::time::{Duration, Instant};

use super::folders::{FolderSet, collect_folders};
use super::rounds::{describe_runs, has_time_for_another_round};
use super::samples::Samples;
use super::variants::{VARIANTS, Variant};
use crate::TemporaryTree;
use crate::threads::count_available_threads;
use crate::timing::time;

const SEED: u64 = 1;

pub fn measure_listing(files: u64) -> io::Result<String> {
    let start = Instant::now();
    let tree = TemporaryTree::generate(files, SEED)?;
    let report = measure_tree(tree.root(), start);
    tree.remove()?;
    report
}

fn measure_tree(root: &Path, start: Instant) -> io::Result<String> {
    let set = collect_folders(&root.canonicalize()?)?;
    let thread_counts = [1, count_available_threads()];
    time_variant(&VARIANTS[1], &set, 1)?;

    let mut samples = Samples::default();
    let mut system_call_counts = String::new();
    let (mut completed_runs, mut longest_round) = (0, Duration::ZERO);
    while has_time_for_another_round(completed_runs, start.elapsed(), longest_round) {
        let round_start = Instant::now();
        for threads in thread_counts {
            for variant in &VARIANTS {
                let duration = time_variant(variant, &set, threads)?;
                samples.add(label(variant, threads), duration);
            }
        }
        system_call_counts = time_system_calls(&set, &mut samples)?;
        completed_runs += 1;
        longest_round = longest_round.max(round_start.elapsed());
    }

    Ok(format!(
        "folders: {}\nentries: {}\n{}\n{}{system_call_counts}total time: {:.0} s",
        set.folders.len(),
        set.entries,
        describe_runs(completed_runs),
        samples.describe(),
        start.elapsed().as_secs_f64(),
    ))
}

fn label(variant: &Variant, threads: usize) -> String {
    let unit = if threads == 1 { "thread" } else { "threads" };
    format!("{}, {threads} {unit}", variant.label)
}

fn time_variant(variant: &Variant, set: &FolderSet, threads: usize) -> io::Result<Duration> {
    let (entries, duration) = time(|| variant.count_all_entries(&set.folders, threads));
    let entries = entries?;
    if entries != set.entries {
        return Err(io::Error::other(format!(
            "{} found {entries} entries instead of {}",
            variant.label, set.entries
        )));
    }
    Ok(duration)
}

#[cfg(target_os = "macos")]
fn time_system_calls(set: &FolderSet, samples: &mut Samples) -> io::Result<String> {
    super::system_calls::time_system_calls(set, samples)
}

#[cfg(not(target_os = "macos"))]
fn time_system_calls(_set: &FolderSet, _samples: &mut Samples) -> io::Result<String> {
    Ok("the system calls of the bulk listing are measured on macOS only\n".to_string())
}
