use deepwash_core::model::Ticks;

use crate::run::Findings;
use crate::tui::list::{Grouping, Row, put_titles_between};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Going {
    Along,
    Group(usize),
    Item(usize),
}

pub fn list_what_goes(findings: &Findings, ticks: &Ticks) -> Vec<Going> {
    let plan = &findings.plan;
    let ticked = (0..plan.items.len()).filter(|position| ticks.holds(*position));
    let (along, alone): (Vec<usize>, Vec<usize>) =
        ticked.partition(|position| ticks.goes_with_another(*position));
    let group = |positions: &[usize]| {
        let rows = put_titles_between(plan, positions, Grouping::ByKind).into_iter();
        rows.map(|row| match row {
            Row::Title(position) | Row::Family(position) => Going::Group(position),
            Row::Item(position) => Going::Item(position),
        })
    };
    let mut rows: Vec<Going> = group(&alone).collect();
    if !along.is_empty() {
        rows.push(Going::Along);
        rows.extend(group(&along));
    }
    rows
}
