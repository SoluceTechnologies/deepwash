use std::fs;
use std::io;
use std::thread;
use std::time::{Duration, Instant};

use deepwash_core::metrics::{RecentLoad, Sampler, judge_health};
use deepwash_core::model::CancelToken;

use crate::platform::read_own_processor_time;

const INTERVAL: Duration = Duration::from_secs(1);
const TICKS_PER_SECOND: u64 = 100;
const FIELDS_BEFORE_THE_USER_TIME: usize = 11;

pub fn measure_sampling(seconds: u64) -> io::Result<String> {
    let started = Instant::now();
    let before = read_own_processor_time()?;
    let mut sampler = Sampler::new(INTERVAL);
    let mut recent = RecentLoad::default();
    for number in 1..=seconds {
        let snapshot = sampler.sample(&CancelToken::new());
        recent.note(&snapshot);
        judge_health(&snapshot, &recent);
        let next = started + INTERVAL * u32::try_from(number).unwrap_or(u32::MAX);
        thread::sleep(next.saturating_duration_since(Instant::now()));
    }
    let used = read_own_processor_time()?.saturating_sub(before);
    Ok(describe_use("sampler alone", used, started.elapsed()))
}

pub fn measure_program(number: u32, seconds: u64) -> io::Result<String> {
    let started = Instant::now();
    let before = read_processor_time_of(number)?;
    thread::sleep(Duration::from_secs(seconds));
    let used = read_processor_time_of(number)?.saturating_sub(before);
    Ok(describe_use("program", used, started.elapsed()))
}

fn describe_use(what: &str, used: Duration, elapsed: Duration) -> String {
    let share = used.as_secs_f64() * 100.0 / elapsed.as_secs_f64();
    format!(
        "{what}: {:.1} ms of processor time in {:.1} s\nshare of one core: {share:.2} %",
        used.as_secs_f64() * 1_000.0,
        elapsed.as_secs_f64(),
    )
}

fn read_processor_time_of(number: u32) -> io::Result<Duration> {
    let status = fs::read_to_string(format!("/proc/{number}/stat"))?;
    parse_processor_time(&status).ok_or_else(|| io::ErrorKind::InvalidData.into())
}

fn parse_processor_time(status: &str) -> Option<Duration> {
    let (_, after_the_name) = status.rsplit_once(") ")?;
    let mut fields = after_the_name.split(' ').skip(FIELDS_BEFORE_THE_USER_TIME);
    let user: u64 = fields.next()?.parse().ok()?;
    let system: u64 = fields.next()?.parse().ok()?;
    Some(Duration::from_millis(
        (user + system) * 1_000 / TICKS_PER_SECOND,
    ))
}

#[cfg(test)]
mod tests;
