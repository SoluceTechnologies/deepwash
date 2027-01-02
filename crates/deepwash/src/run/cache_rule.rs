use deepwash_core::model::Item;
use deepwash_core::providers::read_rule_id;
use deepwash_core::rules::{Rule, RuleBook};

pub fn find_rule(item: &Item) -> Option<&'static Rule> {
    let id = read_rule_id(item)?;
    RuleBook::load().ok()?.find(id)
}
