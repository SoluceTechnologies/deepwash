use std::time::Duration;

use crate::timing::Timings;

#[derive(Default)]
pub struct Samples {
    durations_by_label: Vec<(String, Vec<Duration>)>,
}

impl Samples {
    pub fn add(&mut self, label: String, duration: Duration) {
        match self
            .durations_by_label
            .iter_mut()
            .find(|(known, _)| *known == label)
        {
            Some((_, durations)) => durations.push(duration),
            None => self.durations_by_label.push((label, vec![duration])),
        }
    }

    pub fn describe(self) -> String {
        self.durations_by_label
            .into_iter()
            .filter_map(|(label, durations)| {
                let median = Timings::from_runs(durations)?.median;
                Some(format!(
                    "{label}: {:.1} ms\n",
                    median.as_secs_f64() * 1000.0
                ))
            })
            .collect()
    }
}
