use std::cmp::{Ordering, Reverse};
use std::collections::HashMap;

use deepwash_core::exec::StillThere;
use deepwash_core::journal::Outcome;
use deepwash_core::model::{CancelToken, Item, Provider, Risk, State, Tool};

use deepwash_core::providers::uninstall::is_left_by_what_is_gone;

use super::waiting::tell_when_slow;
use super::{Done, Findings, Observer, may_be_the_only_copy};

pub const LOSES_DATA: &str = "loses its data";
pub const MAY_TAKE_MORE: &str = "may take more";
pub const WHAT_IS_STILL_THERE: &str = "Looking at what is still there.";

pub fn is_an_application(item: &Item) -> bool {
    item.tool == Tool::Uninstall && !is_left_behind(item)
}

pub fn is_left_behind(item: &Item) -> bool {
    let has_an_application = !item.blocked_by.is_empty();
    item.tool == Tool::Uninstall && (has_an_application || is_left_by_what_is_gone(item))
}

pub fn hold_applications(items: &[Item]) -> bool {
    items.iter().any(|item| item.tool == Tool::Uninstall)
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
        let rank = |item: &Item| {
            (
                is_left_by_what_is_gone(item),
                item.state != State::Available,
            )
        };
        let by_group = rank(one).cmp(&rank(other));
        by_group.then_with(|| compare(one, other))
    });
    let with_what_is_below = applications.into_iter().flat_map(|position| {
        let leftovers = below.remove(&position).unwrap_or_default();
        [position].into_iter().chain(leftovers)
    });
    with_what_is_below.collect()
}

pub fn list_leftovers_inside(items: &[Item], around: &Item) -> Vec<usize> {
    let folder = around.find_path().filter(|_| is_left_behind(around));
    let is_inside = |item: &Item| {
        let path = item.find_path().filter(|_| is_left_behind(item));
        path.zip(folder)
            .is_some_and(|(path, folder)| path != folder && path.starts_with(folder))
    };
    let places = items.iter().enumerate();
    places
        .filter(|(_, item)| is_inside(item))
        .map(|(position, _)| position)
        .collect()
}

pub fn say_what_it_takes(item: &Item) -> Option<&'static str> {
    match item.risk {
        Risk::Data if !is_an_application(item) => None,
        Risk::Data if may_be_the_only_copy(item) => Some(LOSES_DATA),
        Risk::Data => Some(MAY_TAKE_MORE),
        Risk::Costly | Risk::Safe => None,
    }
}

pub fn tell_namesakes_apart(item: &Item, items: &[Item]) -> Option<String> {
    let mut others = items.iter().filter(|other| {
        is_an_application(other) && other.id != item.id && other.label == item.label
    });
    let has_a_namesake = is_an_application(item) && others.any(|other| other.group == item.group);
    let package = item.details.first().filter(|_| has_a_namesake)?;
    Some(package.1.clone())
}

pub fn put_applications_in_order(items: &mut Vec<Item>) {
    if !hold_applications(items) {
        return;
    }
    let order = put_leftovers_below(items, 0..items.len(), compare_sizes);
    let mut taken: Vec<Option<Item>> = std::mem::take(items).into_iter().map(Some).collect();
    items.extend(order.into_iter().filter_map(|place| taken[place].take()));
}

pub fn list_what_is_still_there(
    provider: &dyn Provider,
    findings: &Findings,
    done: &mut Done,
    (observer, cancel): (&mut dyn Observer, &CancelToken),
) {
    let Done { report, results } = done;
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
        let waited = !item.blocked_by.is_empty() && item.blocked_by.iter().all(has_gone);
        waited && !has_gone(&item.id)
    });
    let not_tried = leftovers.filter(|item| !findings.selection.holds(item));
    let not_tried = not_tried.filter_map(|item| {
        let path = item.find_path()?.to_path_buf();
        Some(match explain_why_it_was_refused(item, findings) {
            Some(reason) => StillThere::Refused { path, reason },
            None => StillThere::NotSelected(path),
        })
    });
    report.still_there.extend(not_tried);
    let still_there = &mut report.still_there;
    let looked = tell_when_slow(observer, WHAT_IS_STILL_THERE, || {
        provider.list_what_was_not_shown(&findings.plan, &gone, cancel)
    });
    match looked {
        Ok(places) => still_there.extend(places.into_iter().map(StillThere::NotShown)),
        Err(problem) => still_there.push(StillThere::NotLookedAt(problem)),
    }
}

fn explain_why_it_was_refused(item: &Item, findings: &Findings) -> Option<String> {
    if let State::Protected(why) | State::Skipped(why) = &item.state {
        return Some(why.text.clone());
    }
    let mut refused = findings.refused_choices.iter();
    let refused = refused.find(|refused| refused.id == item.id);
    refused.map(|refused| refused.reason.clone())
}
