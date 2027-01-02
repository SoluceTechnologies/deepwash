use std::io;
use std::path::Path;
use std::sync::{Arc, mpsc};
use std::thread;
use std::time::{Duration, Instant};

use deepwash_core::config::Config;
use deepwash_core::model::{CancelToken, Provider, ScanEvent, State};
use deepwash_core::providers::Projects;

use crate::measure::start_walker;
use crate::threads::count_available_threads;
use crate::timing::Timings;

struct ProjectScan {
    first_item: Duration,
    last_item: Duration,
    first_size: Duration,
    with_sizes: Duration,
    offered: usize,
    ticked: usize,
}

pub fn measure_project_scan(
    path: &Path,
    threads: Option<usize>,
    run_count: usize,
) -> io::Result<String> {
    let home = path.canonicalize()?;
    let threads = threads.unwrap_or_else(count_available_threads);
    let projects = Projects {
        roots: vec![home.clone()],
        mounts_left_out: Vec::new(),
        extra_names: Vec::new(),
        config: Config::default(),
        home,
        walker: Arc::new(start_walker(threads)?),
    };
    let scans = (0..run_count)
        .map(|_| time_scan(&projects))
        .collect::<io::Result<Vec<_>>>()?;
    let last_scan = scans.last();
    let last_scan = last_scan.ok_or_else(|| io::Error::other("at least one run is needed"))?;
    Ok(format!(
        "offered: {}\nticked: {}\nthreads: {threads}\n{}\n{}\n{}\n{}",
        last_scan.offered,
        last_scan.ticked,
        describe("first item", &scans, |scan| scan.first_item),
        describe("last item", &scans, |scan| scan.last_item),
        describe("first size", &scans, |scan| scan.first_size),
        describe("with sizes", &scans, |scan| scan.with_sizes),
    ))
}

fn time_scan(projects: &Projects) -> io::Result<ProjectScan> {
    let (sender, receiver) = mpsc::channel();
    let started = Instant::now();
    let watcher = thread::spawn(move || {
        let mut scan = ProjectScan {
            first_item: Duration::MAX,
            last_item: Duration::ZERO,
            first_size: Duration::MAX,
            with_sizes: Duration::ZERO,
            offered: 0,
            ticked: 0,
        };
        for event in receiver {
            match event {
                ScanEvent::Item(item) => {
                    scan.last_item = started.elapsed();
                    scan.first_item = scan.first_item.min(scan.last_item);
                    scan.offered += usize::from(item.state == State::Available);
                }
                ScanEvent::Sized { preselected, .. } => {
                    scan.first_size = scan.first_size.min(started.elapsed());
                    scan.ticked += usize::from(preselected);
                }
                ScanEvent::Progress { .. }
                | ScanEvent::Seen(_)
                | ScanEvent::Waits(_)
                | ScanEvent::Note(_)
                | ScanEvent::Missed(_) => {}
            }
        }
        scan.with_sizes = started.elapsed();
        scan
    });
    let outcome = projects.scan(&CancelToken::new(), &sender);
    drop(sender);
    let scan = watcher.join();
    outcome.map_err(io::Error::other)?;
    scan.map_err(|_| io::Error::other("the thread that receives the items stopped"))
}

fn describe(
    name: &str,
    scans: &[ProjectScan],
    read_duration: impl Fn(&ProjectScan) -> Duration,
) -> String {
    let durations = scans.iter().map(read_duration).collect();
    Timings::from_runs(durations).map_or_else(String::new, |timings| {
        format!(
            "{name}: median {:.3} s, slowest {:.3} s",
            timings.median.as_secs_f64(),
            timings.slowest.as_secs_f64()
        )
    })
}
