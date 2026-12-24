use std::cmp::Reverse;
use std::collections::HashMap;

use deepwash_core::model::{Item, Plan};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Row {
    Title(usize),
    Item(usize),
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Sort {
    #[default]
    Grouped,
    Biggest,
    Oldest,
    Name,
}

impl Sort {
    pub fn choose_next(self) -> Self {
        match self {
            Self::Grouped => Self::Biggest,
            Self::Biggest => Self::Oldest,
            Self::Oldest => Self::Name,
            Self::Name => Self::Grouped,
        }
    }

    pub fn order(self, plan: &Plan, positions: &mut [usize]) {
        let find = |position: &usize| plan.items.get(*position);
        match self {
            Self::Grouped => {}
            Self::Biggest => positions.sort_by_key(|position| {
                Reverse(find(position).map(|item| item.size.known_bytes()))
            }),
            Self::Oldest => positions.sort_by_key(|position| {
                let last_used = find(position).and_then(|item| item.last_used);
                (last_used.is_none(), last_used)
            }),
            Self::Name => positions
                .sort_by_key(|position| find(position).map(|item| (&*item.label, &*item.group))),
        }
    }
}

pub fn is_matched(item: &Item, wanted: &str) -> bool {
    let holds = |text: &str| text.to_lowercase().contains(wanted);
    wanted.is_empty() || holds(&item.label) || holds(&item.group)
}

pub fn put_titles_between(plan: &Plan, positions: &[usize]) -> Vec<Row> {
    let find_group = |position: &usize| plan.items.get(*position).map(|item| item.group.as_str());
    let mut places: HashMap<Option<&str>, usize> = HashMap::new();
    let mut groups: Vec<Vec<usize>> = Vec::new();
    for position in positions {
        let place = *places.entry(find_group(position)).or_insert(groups.len());
        match groups.get_mut(place) {
            Some(group) => group.push(*position),
            None => groups.push(vec![*position]),
        }
    }
    let mut rows = Vec::with_capacity(positions.len() + groups.len());
    for group in groups {
        rows.extend(group.first().map(|first| Row::Title(*first)));
        rows.extend(group.into_iter().map(Row::Item));
    }
    rows
}
