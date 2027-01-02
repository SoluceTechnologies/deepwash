use std::time::Duration;

use clap::{Args, value_parser};

const USUAL_INTERVAL: u32 = 1;
const LONGEST_INTERVAL: i64 = 3_600;

#[derive(Debug, Default, Clone, Args)]
#[command(
    after_help = "It only looks: nothing is changed, and no program is stopped. Processor use, disk activity and network rates need two samples. So a single answer takes two, one interval apart, and --watch starts after one second at most. In a terminal, the page is renewed after each interval, with or without --watch. --json --watch writes one document on each line, until Ctrl-C or until nobody reads it any more."
)]
pub struct StatusArgs {
    #[arg(
        long,
        help = "Go on, with one answer after each interval, until Ctrl-C"
    )]
    pub watch: bool,
    #[arg(
        long,
        value_name = "SECONDS",
        value_parser = value_parser!(u32).range(1..=LONGEST_INTERVAL),
        help = "Time between two samples, from 1 to 3600 [default: 1]"
    )]
    pub interval: Option<u32>,
}

impl StatusArgs {
    pub fn choose_interval(&self) -> Duration {
        let seconds = self.interval.unwrap_or(USUAL_INTERVAL);
        Duration::from_secs(seconds.into())
    }
}
