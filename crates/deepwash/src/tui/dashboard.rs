use std::time::Duration;

use crate::commands::Sample;

const OLDEST_FRESH_SAMPLE: Duration = Duration::from_secs(3);

#[derive(Debug, Default)]
pub struct Dashboard {
    pub latest: Option<Sample>,
    pub first_line: usize,
    arrived: Duration,
}

impl Dashboard {
    pub fn take(&mut self, sample: Sample, now: Duration) {
        self.latest = Some(sample);
        self.arrived = now;
    }

    pub fn find_age(&self, now: Duration) -> Option<Duration> {
        let age = now.saturating_sub(self.arrived);
        (self.latest.is_some() && age > OLDEST_FRESH_SAMPLE).then_some(age)
    }

    pub fn scroll(&mut self, distance: isize) {
        self.first_line = self.first_line.saturating_add_signed(distance);
    }
}
