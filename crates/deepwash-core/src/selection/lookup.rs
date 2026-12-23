use std::collections::HashSet;

use super::SelectionError;
use crate::model::{Item, Plan};
use crate::sanitize::clean_text;

pub(super) fn find_item<'a>(plan: &'a Plan, id: &str) -> Result<&'a Item, SelectionError> {
    let clean_id = || clean_text(id.as_ref());
    let mut matching_items = plan.items.iter().filter(|item| item.id == id);
    let item = matching_items
        .next()
        .ok_or_else(|| SelectionError::UnknownId { id: clean_id() })?;
    if matching_items.next().is_some() {
        return Err(SelectionError::SharedId { id: clean_id() });
    }
    Ok(item)
}

pub(super) fn collect_shared_ids(plan: &Plan) -> HashSet<&str> {
    let mut seen_ids = HashSet::new();
    plan.items
        .iter()
        .map(|item| item.id.as_str())
        .filter(|id| !seen_ids.insert(*id))
        .collect()
}
