use std::io;
use std::path::Path;
use std::time::{Duration, Instant};

use super::folders::{FolderSet, collect_folders};
use super::rounds::{describe_runs, run_rounds};
use super::samples::Samples;
use super::variants::{VARIANTS, Variant};
use super::wide_folder::{WIDE_FOLDER_FILES, create_wide_folder};
use crate::TemporaryTree;
use crate::threads::count_available_threads;
use crate::timing::time;

const SEED: u64 = 1;
const PORTABLE_TIME_LIMIT: Duration = Duration::from_secs(100);
#[cfg(target_os = "macos")]
const SYSTEM_CALL_TIME_LIMIT: Duration = Duration::from_secs(160);

pub fn measure_listing(files: u64, report: &mut dyn FnMut(&str)) -> io::Result<()> {
    let start = Instant::now();
    let tree = TemporaryTree::generate(files, SEED)?;
    let outcome = measure_tree(tree.root(), start, report);
    tree.remove()?;
    report(&format!(
        "total time: {:.0} s",
        start.elapsed().as_secs_f64()
    ));
    outcome
}

fn measure_tree(root: &Path, start: Instant, report: &mut dyn FnMut(&str)) -> io::Result<()> {
    let set = collect_folders(&root.canonicalize()?)?;
    report(&format!(
        "folders: {}\nentries: {}",
        set.folders.len(),
        set.entries
    ));
    let portable = measure_variants(&set, start, report);
    let system_calls = measure_system_calls(&set, start, report);
    portable.and(system_calls)
}

fn measure_variants(
    set: &FolderSet,
    start: Instant,
    report: &mut dyn FnMut(&str),
) -> io::Result<()> {
    let thread_counts = [1, count_available_threads()];
    let _the_rounds_report_its_error = time_variant(&VARIANTS[1], set, 1);
    let (completed_runs, samples) = run_rounds(start, PORTABLE_TIME_LIMIT, &mut |samples| {
        for threads in thread_counts {
            for variant in &VARIANTS {
                let label = label(variant, threads);
                if samples.has_failed(&label) {
                    continue;
                }
                match time_variant(variant, set, threads) {
                    Ok(duration) => samples.add(label, duration),
                    Err(error) => samples.fail(label, error),
                }
            }
        }
    });
    report_part(completed_runs, PORTABLE_TIME_LIMIT, &samples, report)
}

fn report_part(
    completed_runs: usize,
    time_limit: Duration,
    samples: &Samples,
    report: &mut dyn FnMut(&str),
) -> io::Result<()> {
    report(&format!(
        "{}\n{}",
        describe_runs(completed_runs, time_limit),
        samples.describe()
    ));
    if samples.has_failures() {
        return Err(io::Error::other(
            "some measurements failed, see the lines above",
        ));
    }
    Ok(())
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

fn measure_system_calls(
    set: &FolderSet,
    start: Instant,
    report: &mut dyn FnMut(&str),
) -> io::Result<()> {
    let wide_folder = create_wide_folder()?;
    report(&format!("wide folder: {WIDE_FOLDER_FILES} files"));
    let outcome = time_system_calls(set, wide_folder.path(), start, report);
    wide_folder.close()?;
    outcome
}

#[cfg(target_os = "macos")]
fn time_system_calls(
    set: &FolderSet,
    wide_folder: &Path,
    start: Instant,
    report: &mut dyn FnMut(&str),
) -> io::Result<()> {
    let wide_set = collect_folders(&wide_folder.canonicalize()?)?;
    report("system calls of the bulk listing, all on 1 thread:");
    let (completed_runs, samples) = run_rounds(start, SYSTEM_CALL_TIME_LIMIT, &mut |samples| {
        super::system_calls::time_system_calls(set, &wide_set, samples);
    });
    report_part(completed_runs, SYSTEM_CALL_TIME_LIMIT, &samples, report)
}

#[cfg(not(target_os = "macos"))]
fn time_system_calls(
    _set: &FolderSet,
    _wide_folder: &Path,
    _start: Instant,
    report: &mut dyn FnMut(&str),
) -> io::Result<()> {
    report("the system calls of the bulk listing are measured on macOS only");
    Ok(())
}
