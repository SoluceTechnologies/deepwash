use std::ops::Add;

use deepwash_core::model::{Item, Size, State, Ticks, Tool, add_sizes};
use deepwash_core::rules::Family;

use super::{Findings, find_rule, goes_to_the_trash};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Counted {
    pub items: usize,
    pub size: Size,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reclaimable {
    pub items: usize,
    pub size: Size,
    pub families: Vec<(Family, Counted)>,
    pub goes_to_the_trash: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Summary {
    pub could_be_freed: Reclaimable,
    pub ticked: Counted,
    pub not_available: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Total {
    pub could_be_freed: Size,
    pub ticked: Size,
}

impl Counted {
    fn read(items: &[&Item]) -> Self {
        Self {
            items: items.len(),
            size: add_sizes(items),
        }
    }

    fn as_lower_bound(self) -> Self {
        Self {
            size: self.size.as_lower_bound(),
            ..self
        }
    }
}

impl Default for Reclaimable {
    fn default() -> Self {
        Self {
            items: 0,
            size: Size::Exact(0),
            families: Vec::new(),
            goes_to_the_trash: false,
        }
    }
}

impl Reclaimable {
    pub fn read(findings: &Findings, ticks: &Ticks) -> Self {
        let items = ticks.list_what_could_be_ticked(&findings.plan, &findings.selection);
        let count = |items: &[&Item]| {
            let counted = Counted::read(items);
            if findings.plan.is_incomplete {
                counted.as_lower_bound()
            } else {
                counted
            }
        };
        let all = count(&items);
        let families = group_by_family(&items).into_iter();
        Self {
            items: all.items,
            size: all.size,
            families: families
                .map(|(family, items)| (family, count(&items)))
                .collect(),
            goes_to_the_trash: items.iter().any(|item| goes_to_the_trash(item)),
        }
    }

    pub fn find_family(&self, wanted: Family) -> Size {
        let mut families = self.families.iter();
        let found = families.find(|(family, _)| *family == wanted);
        found.map_or(Size::Exact(0), |(_, counted)| counted.size)
    }
}

fn group_by_family<'plan>(items: &[&'plan Item]) -> Vec<(Family, Vec<&'plan Item>)> {
    let mut families: Vec<(Family, Vec<&Item>)> = Vec::new();
    for item in items {
        let Some(rule) = find_rule(item) else {
            continue;
        };
        match families
            .iter_mut()
            .find(|(family, _)| *family == rule.family)
        {
            Some((_, members)) => members.push(item),
            None => families.push((rule.family, vec![item])),
        }
    }
    families
}

impl Summary {
    pub fn read(findings: &Findings) -> Self {
        let items = findings.plan.items.iter();
        let ticks = Ticks::read(&findings.plan, &findings.selection);
        let ticked: Vec<&Item> = findings.iterate_ticked().collect();
        Self {
            could_be_freed: Reclaimable::read(findings, &ticks),
            ticked: Counted::read(&ticked),
            not_available: items.filter(|item| item.state != State::Available).count(),
        }
    }
}

impl Total {
    pub fn add_up<'tool>(
        tools: impl Iterator<Item = (Tool, Option<(&'tool Reclaimable, Size)>)>,
    ) -> Self {
        let mut total = Self {
            could_be_freed: Size::Exact(0),
            ticked: Size::Exact(0),
        };
        let mut is_complete = true;
        for (tool, answer) in tools {
            let Some((reclaimable, ticked)) = answer else {
                is_complete &= tool == Tool::Installer;
                continue;
            };
            if !reclaimable.goes_to_the_trash {
                total.could_be_freed = total.could_be_freed.add(reclaimable.size);
                total.ticked = total.ticked.add(ticked);
            }
        }
        if !is_complete {
            total.could_be_freed = total.could_be_freed.as_lower_bound();
        }
        total
    }

    pub fn is_nothing_known(&self) -> bool {
        self.could_be_freed.known_bytes() == 0
    }
}
