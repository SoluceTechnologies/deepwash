mod load;
mod parts;
mod rules;

pub use load::RecentLoad;
pub use parts::{write_apart, write_share};

use super::snapshot::{Part, Snapshot};
use parts::{judge_battery, judge_disks, judge_memory, judge_processor, judge_sensors, judge_swap};

const BEST_SCORE: u8 = 100;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Health {
    pub score: u8,
    pub reasons: Vec<Penalty>,
    pub not_checked: Vec<Part>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Penalty {
    pub part: Part,
    pub subject: Option<String>,
    pub points: u8,
    pub text: String,
}

#[derive(Default)]
struct Verdict {
    penalty: Option<Penalty>,
    is_sure: bool,
}

pub fn judge_health(snapshot: &Snapshot, recent: &RecentLoad) -> Health {
    let mut verdicts = [
        (Part::Disks, judge_disks(snapshot)),
        (Part::Memory, judge_memory(&snapshot.memory)),
        (Part::Swap, judge_swap(&snapshot.memory)),
        (Part::Processor, judge_processor(recent)),
        (Part::Temperatures, judge_sensors(snapshot)),
        (Part::Battery, judge_battery(snapshot)),
    ];
    if !snapshot.is_complete {
        verdicts = verdicts.map(|(part, _)| (part, Verdict::default()));
    }
    let not_checked = verdicts.iter().filter(|(_, verdict)| !verdict.is_sure);
    let not_checked = not_checked.map(|(part, _)| *part).collect();
    let mut reasons: Vec<Penalty> = verdicts
        .into_iter()
        .filter_map(|(_, verdict)| verdict.penalty)
        .collect();
    reasons.sort_by_key(|reason| std::cmp::Reverse(reason.points));
    let score = reasons.iter().fold(BEST_SCORE, |score, reason| {
        score.saturating_sub(reason.points)
    });
    Health {
        score,
        reasons,
        not_checked,
    }
}
