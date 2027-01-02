use std::fmt::Display;
use std::time::Duration;

use crate::timing::Timings;

#[derive(Default)]
pub struct Samples {
    durations_by_label: Vec<(String, Vec<Duration>)>,
    #[cfg_attr(
        not(target_os = "macos"),
        allow(dead_code, reason = "only the system call passes of macOS add notes")
    )]
    notes: Vec<String>,
    failures: Vec<(String, String)>,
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

    #[cfg(target_os = "macos")]
    pub fn note(&mut self, line: String) {
        if !self.notes.contains(&line) {
            self.notes.push(line);
        }
    }

    pub fn fail(&mut self, label: String, error: impl Display) {
        self.failures.push((label, error.to_string()));
    }

    pub fn has_failed(&self, label: &str) -> bool {
        self.failures.iter().any(|(failed, _)| failed == label)
    }

    pub fn has_failures(&self) -> bool {
        !self.failures.is_empty()
    }

    pub fn describe(&self) -> String {
        let figures = self
            .durations_by_label
            .iter()
            .filter_map(|(label, durations)| {
                let median = Timings::from_runs(durations.clone())?.median;
                Some(format!(
                    "{label}: {:.1} ms\n",
                    median.as_secs_f64() * 1000.0
                ))
            });
        let notes = self.notes.iter().map(|note| format!("{note}\n"));
        let failures = self
            .failures
            .iter()
            .map(|(label, error)| format!("{label}: failed: {error}\n"));
        figures.chain(notes).chain(failures).collect()
    }
}
