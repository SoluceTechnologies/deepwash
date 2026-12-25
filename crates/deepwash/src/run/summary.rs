use deepwash_core::model::{Item, Size, State, Ticks, add_sizes};

use super::Findings;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Counted {
    pub items: usize,
    pub size: Size,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Summary {
    pub could_be_freed: Counted,
    pub ticked: Counted,
    pub not_available: usize,
}

impl Default for Counted {
    fn default() -> Self {
        Self {
            items: 0,
            size: Size::Exact(0),
        }
    }
}

impl Counted {
    pub fn read<'plan>(items: impl Iterator<Item = &'plan Item>) -> Self {
        let items: Vec<&Item> = items.collect();
        Self {
            items: items.len(),
            size: add_sizes(&items),
        }
    }

    pub fn count_what_could_be_freed(findings: &Findings, ticks: &Ticks) -> Self {
        let items = ticks.list_what_could_be_ticked(&findings.plan, &findings.selection);
        let counted = Self::read(items.into_iter());
        if !findings.plan.is_incomplete {
            return counted;
        }
        Self {
            size: counted.size.as_lower_bound(),
            ..counted
        }
    }
}

impl Summary {
    pub fn read(findings: &Findings) -> Self {
        let items = findings.plan.items.iter();
        let ticks = Ticks::read(&findings.plan, &findings.selection);
        Self {
            could_be_freed: Counted::count_what_could_be_freed(findings, &ticks),
            ticked: Counted::read(findings.iterate_ticked()),
            not_available: items.filter(|item| item.state != State::Available).count(),
        }
    }
}
