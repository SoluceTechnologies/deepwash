use std::io;
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use deepwash_core::model::{CancelToken, Size};
use deepwash_core::platform::Mounts;
use deepwash_core::scan::{Measured, Walker};
use deepwash_core::units::format_size;

use crate::memory::read_peak_bytes;
use crate::threads::count_available_threads;
use crate::timing::{Timings, time};

pub fn measure_folder(path: &Path, threads: Option<usize>, run_count: usize) -> io::Result<String> {
    let path = path.canonicalize()?;
    let threads = threads.unwrap_or_else(count_available_threads);
    let walker = start_walker(threads)?;
    let (measures, durations): (Vec<Measured>, Vec<Duration>) = (0..run_count)
        .map(|_| time(|| walker.measure(&path, &CancelToken::new())))
        .unzip();
    let (Some(last_measure), Some(timings)) = (measures.last(), Timings::from_runs(durations))
    else {
        return Err(io::Error::other("at least one run is needed"));
    };
    Ok(describe(last_measure, &timings, threads, run_count))
}

pub fn start_walker(threads: usize) -> io::Result<Walker> {
    let mounts = Arc::new(Mounts::load()?);
    Walker::new(Some(threads), mounts).map_err(io::Error::other)
}

fn describe(measured: &Measured, timings: &Timings, threads: usize, run_count: usize) -> String {
    let peak_memory = read_peak_bytes().map_or_else(
        || "not available on this system".to_string(),
        |bytes| format_size(Size::Exact(bytes)),
    );
    format!(
        "size: {} ({:?})\n\
         shared: {} ({} bytes)\n\
         entries: {}\n\
         unreadable folders: {}\n\
         threads: {threads}\n\
         median of {run_count} runs: {:.3} s\n\
         slowest run: {:.3} s\n\
         peak memory: {peak_memory}",
        format_size(measured.size),
        measured.size,
        format_size(Size::Exact(measured.shared_bytes)),
        measured.shared_bytes,
        measured.entries,
        measured.unreadable_folders,
        timings.median.as_secs_f64(),
        timings.slowest.as_secs_f64(),
    )
}
