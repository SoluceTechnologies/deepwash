use deepwash_core::exec::write_with_variables;
use deepwash_core::model::Item;
use deepwash_core::providers::{ALSO_CHANGES, HELD_ELSEWHERE, WHAT_GOES};

use crate::out::words::name_family;
use crate::run::find_rule;

pub(super) const KIND: &str = "Kind";
const NAME: &str = "Name";
const FAMILY: &str = "Family";
const STATE: &str = "State";
pub const COMPOSE_PROJECT: &str = "Compose project";

pub(super) fn find_fact<'item>(item: &'item Item, wanted: &str) -> Option<&'item str> {
    let mut details = item.details.iter();
    let (_, value) = details.find(|(name, _)| name == wanted)?;
    Some(value)
}

pub fn list_facts_of_a_command(item: &Item) -> impl Iterator<Item = String> {
    let facts = [WHAT_GOES, HELD_ELSEWHERE, ALSO_CHANGES].into_iter();
    facts.filter_map(|name| Some(format!("{name}: {}", find_fact(item, name)?)))
}

pub fn write_command(item: &Item) -> Option<String> {
    let words = item.target.find_command_line()?;
    if words.is_empty() {
        return None;
    }
    let passed_on = item.target.list_variables_passed_on();
    Some(write_with_variables(words, passed_on))
}

pub fn say_what_runs(item: &Item) -> Option<String> {
    write_command(item).map(|command| format!("Runs: {command}"))
}

pub fn say_what_else_changes(item: &Item) -> Option<String> {
    Some(format!(
        "{ALSO_CHANGES}: {}",
        find_fact(item, ALSO_CHANGES)?
    ))
}

pub fn find_short_fact(item: &Item) -> Option<&str> {
    let mut details = item.details.iter();
    let fact = details.find(|(name, _)| name == KIND || name == STATE);
    fact.map(|(_, value)| value.as_str())
}

pub fn find_compose_project(item: &Item) -> Option<&str> {
    let mut details = item.details.iter();
    let project = details.find(|(name, _)| name == COMPOSE_PROJECT);
    project.map(|(_, project)| project.as_str())
}

pub fn list_facts(item: &Item) -> Vec<String> {
    let details = item.details.iter().filter(|(name, _)| name != NAME);
    let family = find_rule(item).map(|rule| name_family(rule.family));
    let mut facts: Vec<String> = details
        .map(|(name, value)| match family {
            Some(family) if name == FAMILY => format!("{name}: {family}"),
            _ => format!("{name}: {value}"),
        })
        .collect();
    let has = |wanted: &str| item.details.iter().any(|(name, _)| name == wanted);
    if has(STATE) && !has(COMPOSE_PROJECT) {
        facts.push(format!("{COMPOSE_PROJECT}: none"));
    }
    facts
}
