use std::cmp::{Ordering, Reverse};
use std::collections::HashMap;
use std::path::Path;

use deepwash_core::exec::{Report, StillThere};
use deepwash_core::journal::Outcome;
use deepwash_core::model::{CancelToken, Item, Provider, State, Tool};

use super::{Findings, Results};

pub fn is_an_application(item: &Item) -> bool {
    item.tool == Tool::Uninstall && item.blocked_by.is_empty()
}

pub fn is_left_behind(item: &Item) -> bool {
    item.tool == Tool::Uninstall && !item.blocked_by.is_empty()
}

pub fn hold_applications(items: &[Item]) -> bool {
    items.iter().any(is_an_application)
}

pub fn compare_sizes(item: &Item, other: &Item) -> Ordering {
    let bytes = |item: &Item| Reverse(item.size.known_bytes());
    bytes(item)
        .cmp(&bytes(other))
        .then_with(|| compare_names(item, other))
}

pub fn compare_names(item: &Item, other: &Item) -> Ordering {
    let name = |item: &Item| (item.label.to_lowercase(), item.id.clone());
    name(item).cmp(&name(other))
}

pub fn put_leftovers_below(
    items: &[Item],
    shown: impl Iterator<Item = usize>,
    compare: fn(&Item, &Item) -> Ordering,
) -> Vec<usize> {
    let places = items.iter().enumerate();
    let places: HashMap<&str, usize> = places
        .map(|(position, item)| (item.id.as_str(), position))
        .collect();
    let mut below: HashMap<usize, Vec<usize>> = HashMap::new();
    for position in shown {
        let Some(item) = items.get(position) else {
            continue;
        };
        let mut owners = item.blocked_by.iter();
        match owners.find_map(|id| places.get(id.as_str()).copied()) {
            Some(owner) => below.entry(owner).or_default().push(position),
            None => drop(below.entry(position).or_default()),
        }
    }
    let mut applications: Vec<usize> = below.keys().copied().collect();
    applications.sort_by(|one, other| {
        let (one, other) = (&items[*one], &items[*other]);
        let cannot_go = |item: &Item| item.state != State::Available;
        let by_state = cannot_go(one).cmp(&cannot_go(other));
        by_state.then_with(|| compare(one, other))
    });
    let with_what_is_below = applications.into_iter().flat_map(|position| {
        let leftovers = below.remove(&position).unwrap_or_default();
        [position].into_iter().chain(leftovers)
    });
    with_what_is_below.collect()
}

pub fn put_applications_in_order(items: &mut Vec<Item>) {
    let order = put_leftovers_below(items, 0..items.len(), compare_sizes);
    let mut taken: Vec<Option<Item>> = std::mem::take(items).into_iter().map(Some).collect();
    items.extend(order.into_iter().filter_map(|place| taken[place].take()));
}

pub fn list_what_is_still_there(
    provider: &dyn Provider,
    findings: &Findings,
    results: &Results,
    report: &mut Report,
) {
    let has_gone = |id: &String| {
        let result = results.get(id);
        result.is_some_and(|one| matches!(one.outcome, Outcome::Removed | Outcome::Trashed))
    };
    let applications = findings.plan.items.iter();
    let gone = applications.filter(|item| is_an_application(item) && has_gone(&item.id));
    let gone: Vec<String> = gone.map(|item| item.id.clone()).collect();
    if gone.is_empty() {
        return;
    }
    let leftovers = findings.plan.items.iter().filter(|item| {
        is_left_behind(item) && item.blocked_by.iter().all(has_gone) && !has_gone(&item.id)
    });
    let not_selected = leftovers.filter(|item| !findings.selection.holds(item));
    let not_selected = not_selected.filter_map(|item| item.find_path().map(Path::to_path_buf));
    let still_there = &mut report.still_there;
    still_there.extend(not_selected.map(StillThere::NotSelected));
    match provider.list_what_was_not_shown(&findings.plan, &gone, &CancelToken::new()) {
        Ok(places) => still_there.extend(places.into_iter().map(StillThere::NotShown)),
        Err(problem) => still_there.push(StillThere::NotLookedAt(problem)),
    }
}
