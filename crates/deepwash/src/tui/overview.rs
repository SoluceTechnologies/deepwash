use std::time::SystemTime;

use deepwash_core::model::{Size, Tool};
use deepwash_core::scan::LastTotals;

const FIRST_TOOL: Tool = Tool::IN_THE_OVERVIEW[0];

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DiskNews {
    pub free_space: Option<u64>,
    pub total_space: Option<u64>,
    pub last_totals: Vec<LastTotals>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FreeSpace {
    NotAskedYet,
    NotKnown,
    Known { bytes: u64, of: Option<u64> },
}

#[derive(Debug)]
pub struct Overview {
    pub pointed: Tool,
    pub free_space: FreeSpace,
    last_totals: Vec<LastTotals>,
}

impl Default for Overview {
    fn default() -> Self {
        Self {
            pointed: FIRST_TOOL,
            free_space: FreeSpace::NotAskedYet,
            last_totals: Vec::new(),
        }
    }
}

impl Overview {
    pub fn point_further(&mut self, distance: isize) {
        let mut tools = Tool::IN_THE_OVERVIEW.iter();
        let place = tools.position(|tool| *tool == self.pointed);
        let wanted = place.unwrap_or_default().saturating_add_signed(distance);
        let wanted = wanted.min(Tool::IN_THE_OVERVIEW.len() - 1);
        self.pointed = Tool::IN_THE_OVERVIEW
            .get(wanted)
            .copied()
            .unwrap_or(self.pointed);
    }

    pub fn take_news(&mut self, news: DiskNews) {
        self.free_space = news
            .free_space
            .map_or(FreeSpace::NotKnown, |bytes| FreeSpace::Known {
                bytes,
                of: news.total_space,
            });
        for total in news.last_totals {
            if self.find_last_total(total.tool).is_none() {
                self.last_totals.push(total);
            }
        }
    }

    pub fn remember_total(&mut self, tool: Tool, size: Size, at: SystemTime) {
        self.forget_total(tool);
        if size.tells_something() {
            self.last_totals.push(LastTotals { tool, size, at });
        }
    }

    pub fn forget_total(&mut self, tool: Tool) {
        self.last_totals.retain(|total| total.tool != tool);
    }

    pub fn find_last_total(&self, tool: Tool) -> Option<&LastTotals> {
        self.last_totals.iter().find(|total| total.tool == tool)
    }
}
