use std::collections::HashMap;
use std::hash::Hash;
use std::time::{Duration, Instant, SystemTime};

const MOST_INTERVALS: u32 = 10;
const SHORTEST_GAP: Duration = sysinfo::MINIMUM_CPU_UPDATE_INTERVAL;

#[derive(Debug, Clone, Copy)]
pub(super) struct Moment {
    pub steady: Instant,
    pub clock: SystemTime,
}

impl Moment {
    pub fn now() -> Self {
        Self {
            steady: Instant::now(),
            clock: SystemTime::now(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum NoRate {
    FirstSample,
    ShortGap,
    LongGap,
}

impl NoRate {
    pub fn explain(self) -> &'static str {
        match self {
            Self::FirstSample => {
                "This is the first sample. Processor use, disk activity and network rates need two"
            }
            Self::ShortGap => "The sample before this one is too recent to compute rates",
            Self::LongGap => "The sample before this one is too old to compute rates",
        }
    }
}

pub(super) struct Pace {
    longest_gap: Duration,
    last: Option<Moment>,
}

impl Pace {
    pub fn new(interval: Duration) -> Self {
        Self {
            longest_gap: interval.saturating_mul(MOST_INTERVALS),
            last: None,
        }
    }

    pub fn advance(&mut self, now: Moment) -> Result<Duration, NoRate> {
        let last = self.last.replace(now).ok_or(NoRate::FirstSample)?;
        let steady_gap = now.steady.saturating_duration_since(last.steady);
        let clock_gap = now.clock.duration_since(last.clock).unwrap_or_default();
        if steady_gap.max(clock_gap) > self.longest_gap {
            return Err(NoRate::LongGap);
        }
        if steady_gap < SHORTEST_GAP {
            return Err(NoRate::ShortGap);
        }
        Ok(steady_gap)
    }

    pub fn forget(&mut self) {
        self.last = None;
    }
}

pub(super) struct Counters<Name> {
    last: HashMap<Name, u64>,
}

impl<Name> Default for Counters<Name> {
    fn default() -> Self {
        let last = HashMap::new();
        Self { last }
    }
}

impl<Name: Eq + Hash + Clone> Counters<Name> {
    pub fn advance(
        &mut self,
        values: HashMap<Name, u64>,
        gap: Option<Duration>,
    ) -> HashMap<Name, Option<f64>> {
        let last = std::mem::replace(&mut self.last, values);
        let Some(gap) = gap else {
            return HashMap::new();
        };
        let in_both = self
            .last
            .iter()
            .filter_map(|(name, value)| Some((name, value, last.get(name)?)));
        in_both
            .map(|(name, value, before)| {
                let growth = value.checked_sub(*before);
                let rate = growth.map(|growth| growth as f64 / gap.as_secs_f64());
                (name.clone(), rate)
            })
            .collect()
    }

    pub fn count_new_from_zero<'names>(&mut self, names: impl Iterator<Item = &'names Name>)
    where
        Name: 'names,
    {
        if self.last.is_empty() {
            return;
        }
        for name in names {
            self.last.entry(name.clone()).or_insert(0);
        }
    }
}
