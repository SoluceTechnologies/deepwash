use std::io;
use std::thread;
use std::time::{Duration, Instant};

use deepwash_core::metrics::{Health, RecentLoad, Sampler, Snapshot, judge_health};
use deepwash_core::model::CancelToken;

use crate::cli::StatusArgs;
use crate::console::Console;
use crate::exit::{Exit, Failure};
use crate::out::json::describe_status_as_document;
use crate::out::text::describe_status;

const LONGEST_FIRST_INTERVAL: Duration = Duration::from_secs(1);
const TIME_BETWEEN_LOOKS: Duration = Duration::from_millis(50);

#[derive(Debug, Clone, PartialEq)]
pub struct Sample {
    pub snapshot: Snapshot,
    pub health: Health,
}

pub struct Watcher {
    sampler: Sampler,
    recent: RecentLoad,
}

impl Watcher {
    pub fn new(interval: Duration) -> Self {
        Self {
            sampler: Sampler::new(interval),
            recent: RecentLoad::default(),
        }
    }

    pub fn look(&mut self, cancel: &CancelToken) -> Option<Sample> {
        let snapshot = self.sampler.sample(cancel);
        if !snapshot.is_complete {
            return None;
        }
        self.recent.note(&snapshot);
        Some(Sample {
            health: judge_health(&snapshot, &self.recent),
            snapshot,
        })
    }
}

pub fn show_status(
    arguments: &StatusArgs,
    cancel: &CancelToken,
    console: &mut Console,
) -> Result<Exit, Failure> {
    let interval = arguments.choose_interval();
    let first_interval = if arguments.watch {
        interval.min(LONGEST_FIRST_INTERVAL)
    } else {
        interval
    };
    let mut watcher = Watcher::new(interval);
    let mut next = Instant::now() + first_interval;
    watcher.look(cancel);
    let mut is_first = true;
    loop {
        let sample = wait_until(next, cancel).then(|| watcher.look(cancel));
        let Some(sample) = sample.flatten() else {
            if arguments.watch {
                return Ok(Exit::Cancelled);
            }
            return Err(Failure::new(Exit::Cancelled, "cancelled"));
        };
        next = (next + interval).max(Instant::now());
        let text = write_sample(&sample, arguments.watch, is_first, console)?;
        if !arguments.watch {
            return Ok(console.deliver(&text, Exit::Success));
        }
        match console.show(&text) {
            Ok(()) => {}
            Err(error) if error.kind() == io::ErrorKind::BrokenPipe => return Ok(Exit::Success),
            Err(error) => {
                let message = format!("the output cannot be written: {error}");
                return Err(Failure::new(Exit::SomeFailed, message));
            }
        }
        is_first = false;
    }
}

fn write_sample(
    sample: &Sample,
    goes_on: bool,
    is_first: bool,
    console: &Console,
) -> Result<String, Failure> {
    if !console.writes_json {
        let between = if is_first { "" } else { "\n" };
        let text = describe_status(sample, console.painter);
        return Ok(format!("{between}{text}"));
    }
    let document = describe_status_as_document(sample);
    let written = if goes_on {
        document.render_on_one_line()
    } else {
        document.render()
    };
    written.map_err(|error| {
        let message = format!("the document cannot be made: {error}");
        Failure::new(Exit::SomeFailed, message)
    })
}

fn wait_until(moment: Instant, cancel: &CancelToken) -> bool {
    while !cancel.is_cancelled() {
        let left = moment.saturating_duration_since(Instant::now());
        if left.is_zero() {
            return true;
        }
        thread::sleep(left.min(TIME_BETWEEN_LOOKS));
    }
    false
}
