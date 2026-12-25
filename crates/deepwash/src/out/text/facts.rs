use deepwash_core::model::{Item, NOT_TICKED};

pub(super) const KIND: &str = "Kind";
const NAME: &str = "Name";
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
    let is_shown = |name: &str| name != NOT_TICKED && name != NAME;
    let details = item.details.iter().filter(|(name, _)| is_shown(name));
    let mut facts: Vec<String> = details
        .map(|(name, value)| format!("{name}: {value}"))
        .collect();
    let has = |wanted: &str| item.details.iter().any(|(name, _)| name == wanted);
    if has(STATE) && !has(COMPOSE_PROJECT) {
        facts.push(format!("{COMPOSE_PROJECT}: none"));
    }
    facts
}
