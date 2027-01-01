use deepwash_core::model::Item;

use crate::out::words::name_family;
use crate::run::find_rule;

pub(super) const KIND: &str = "Kind";
const NAME: &str = "Name";
const FAMILY: &str = "Family";
const STATE: &str = "State";
pub const COMPOSE_PROJECT: &str = "Compose project";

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
