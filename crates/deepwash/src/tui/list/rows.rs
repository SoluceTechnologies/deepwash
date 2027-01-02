use std::cmp::Reverse;
use std::collections::HashMap;

use deepwash_core::model::{DockerKind, Item, Plan, State, Target, Tool};

use crate::out::text::{CAN_GO, CANNOT_GO, COMPOSE_PROJECT, find_compose_project};
use crate::run::{
    EngineSummary, compare_names, compare_sizes, find_rule, goes_to_the_trash, is_an_application,
    is_at, put_leftovers_below,
};
use crate::tui::text;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Row {
    Family(usize),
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
    pub fn choose_first(tool: Tool) -> Self {
        match tool {
            Tool::Uninstall => Self::Biggest,
            _ => Self::default(),
        }
    }

    pub fn choose_next(self, tool: Tool) -> Self {
        match self {
            Self::Biggest if tool == Tool::Uninstall => Self::Name,
            Self::Name if tool == Tool::Uninstall => Self::Biggest,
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

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Grouping {
    #[default]
    ByKind,
    ByProject,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum Group<'plan> {
    Project {
        name: &'plan str,
        engine: &'plan str,
    },
    WithoutProject {
        engine: &'plan str,
    },
    Named(&'plan str),
}

impl<'plan> Group<'plan> {
    fn find(item: &'plan Item, grouping: Grouping) -> Self {
        if item.tool == Tool::Uninstall {
            return Self::Named(name_way_out(item));
        }
        let Target::Docker {
            kind: DockerKind::Container,
            engine,
            ..
        } = &item.target
        else {
            return Self::Named(&item.group);
        };
        match (grouping, find_compose_project(item)) {
            (Grouping::ByKind, _) => Self::Named(&item.group),
            (Grouping::ByProject, Some(name)) => Self::Project { name, engine },
            (Grouping::ByProject, None) => Self::WithoutProject { engine },
        }
    }

    fn find_rank(self) -> (u8, &'plan str, &'plan str) {
        match self {
            Self::Project { name, engine } => (0, name, engine),
            Self::WithoutProject { engine } => (1, engine, ""),
            Self::Named(_) => (2, "", ""),
        }
    }
}

pub fn name_group(item: &Item, grouping: Grouping, engines: &[EngineSummary]) -> String {
    let name = match Group::find(item, grouping) {
        Group::Named(name) => return name.into(),
        Group::Project { name, .. } => format!("{COMPOSE_PROJECT} '{name}'"),
        Group::WithoutProject { .. } => text::WITHOUT_A_PROJECT.into(),
    };
    let mut engines = engines.iter();
    let engine = engines.find(|engine| is_at(item, engine));
    engine.map_or(name.clone(), |engine| {
        format!("{name} ({})", engine.write_name())
    })
}

fn name_way_out(item: &Item) -> &'static str {
    if goes_to_the_trash(item) {
        text::GO_TO_THE_TRASH
    } else {
        text::GO_FOR_GOOD
    }
}

pub fn is_matched(item: &Item, wanted: &str) -> bool {
    let holds = |text: &str| text.to_lowercase().contains(wanted);
    wanted.is_empty()
        || holds(&item.label)
        || holds(&item.group)
        || find_compose_project(item).is_some_and(holds)
}

pub fn put_titles_between(plan: &Plan, positions: &[usize], grouping: Grouping) -> Vec<Row> {
    let mut places: HashMap<Group, usize> = HashMap::new();
    let mut groups: Vec<(Group, Vec<usize>)> = Vec::new();
    for position in positions {
        let Some(item) = plan.items.get(*position) else {
            continue;
        };
        let group = Group::find(item, grouping);
        let place = *places.entry(group).or_insert(groups.len());
        match groups.get_mut(place) {
            Some((_, members)) => members.push(*position),
            None => groups.push((group, vec![*position])),
        }
    }
    if grouping == Grouping::ByProject {
        groups.sort_by_key(|(group, _)| group.find_rank());
    }
    let mut rows = Vec::with_capacity(positions.len() + groups.len());
    for (_, members) in groups {
        rows.extend(members.first().map(|first| Row::Title(*first)));
        rows.extend(members.into_iter().map(Row::Item));
    }
    rows
}

pub fn put_applications_in_rows(plan: &Plan, shown: &[usize], sort: Sort) -> Vec<Row> {
    let compare = match sort {
        Sort::Name => compare_names,
        Sort::Grouped | Sort::Biggest | Sort::Oldest => compare_sizes,
    };
    let order = put_leftovers_below(&plan.items, shown.iter().copied(), compare);
    let mut title = None;
    let mut rows = Vec::with_capacity(order.len() + 2);
    for position in order {
        let item = plan
            .items
            .get(position)
            .filter(|item| is_an_application(item));
        let new_title = item.map(name_state_of_an_application);
        if new_title.is_some() && new_title != title {
            title = new_title;
            rows.push(Row::Title(position));
        }
        rows.push(Row::Item(position));
    }
    rows
}

pub fn name_state_of_an_application(item: &Item) -> &'static str {
    if item.state == State::Available {
        CAN_GO
    } else {
        CANNOT_GO
    }
}

pub fn put_families_above(plan: &Plan, rows: Vec<Row>) -> Vec<Row> {
    let mut last = None;
    let mut with_families = Vec::with_capacity(rows.len());
    for row in rows {
        if let Row::Title(position) = row
            && let Some(item) = plan.items.get(position)
            && item.tool == Tool::Clean
        {
            let family = Some(find_rule(item).map(|rule| rule.family));
            if family != last {
                with_families.push(Row::Family(position));
                last = family;
            }
        }
        with_families.push(row);
    }
    with_families
}
