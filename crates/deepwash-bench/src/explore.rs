use std::io;
use std::path::Path;
use std::time::Duration;

use deepwash_core::model::CancelToken;
use deepwash_core::scan::{Exploration, Explored, FolderFacts};
use deepwash_core::units::format_size;

use crate::measure::start_walker;
use crate::memory::describe_peak_memory;
use crate::threads::count_available_threads;
use crate::timing::{Timings, time};

pub fn explore_folder(path: &Path, threads: Option<usize>, run_count: usize) -> io::Result<String> {
    let path = path.canonicalize()?;
    let threads = threads.unwrap_or_else(count_available_threads);
    let walker = start_walker(threads)?;
    let (explorations, durations): (Vec<(FolderFacts, Explored)>, Vec<Duration>) = (0..run_count)
        .map(|_| {
            let exploration = Exploration::new(path.clone());
            let tree = exploration.share_tree();
            let (explored, duration) = time(|| walker.explore(exploration, &CancelToken::new()));
            ((tree.read(tree.root()), explored), duration)
        })
        .unzip();
    let (Some((whole, explored)), Some(timings)) =
        (explorations.last(), Timings::from_runs(durations))
    else {
        return Err(io::Error::other("at least one run is needed"));
    };
    Ok(format!(
        "{}\nthreads: {threads}\n{}\npeak memory: {}",
        describe_contents(whole, explored),
        timings.describe(run_count),
        describe_peak_memory(),
    ))
}

fn describe_contents(whole: &FolderFacts, explored: &Explored) -> String {
    format!(
        "size: {} ({:?})\n\
         entries: {}\n\
         folders: {}\n\
         complete: {}\n\
         largest files: {}\n\
         old files: {}",
        format_size(whole.size),
        whole.size,
        explored.entries,
        explored.entries - whole.files,
        if explored.is_complete { "yes" } else { "no" },
        explored.largest.len(),
        explored.oldest.len(),
    )
}
