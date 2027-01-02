use std::collections::VecDeque;

use super::rules::SAMPLES_IN_A_ROW;
use crate::metrics::{Percent, Snapshot};

#[derive(Debug, Clone, Default)]
pub struct RecentLoad {
    totals: VecDeque<Percent>,
}

impl RecentLoad {
    pub fn note(&mut self, snapshot: &Snapshot) {
        let Some(total) = snapshot.processor.total else {
            self.totals.clear();
            return;
        };
        self.totals.push_back(total);
        if self.totals.len() > SAMPLES_IN_A_ROW {
            self.totals.pop_front();
        }
    }

    pub(super) fn is_complete(&self) -> bool {
        self.totals.len() == SAMPLES_IN_A_ROW
    }

    pub(super) fn find_lowest(&self) -> Option<f64> {
        let totals = self.totals.iter().map(|total| total.value());
        totals.reduce(f64::min)
    }
}
