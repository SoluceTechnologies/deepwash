use std::collections::{HashMap, HashSet};

use super::SelectionError;
use crate::model::{Item, Plan};
use crate::sanitize::clean_text;

pub(super) struct ItemIndex<'plan> {
    items_by_id: HashMap<&'plan str, Vec<&'plan Item>>,
}

impl<'plan> ItemIndex<'plan> {
    pub(super) fn read(items: impl IntoIterator<Item = &'plan Item>) -> Self {
        let mut items_by_id: HashMap<&str, Vec<&Item>> = HashMap::new();
        for item in items {
            items_by_id.entry(&item.id).or_default().push(item);
        }
        Self { items_by_id }
    }

    pub(super) fn find(&self, id: &str) -> Result<&'plan Item, SelectionError> {
        let clean_id = clean_text(id.as_ref());
        match self.items_by_id.get(id).map(Vec::as_slice) {
            Some([item]) => Ok(item),
            Some(_) => Err(SelectionError::SharedId { id: clean_id }),
            None => Err(SelectionError::UnknownId { id: clean_id }),
        }
    }
}

pub(super) fn collect_shared_ids(plan: &Plan) -> HashSet<&str> {
    let mut seen_ids = HashSet::new();
    plan.items
        .iter()
        .map(|item| item.id.as_str())
        .filter(|id| !seen_ids.insert(*id))
        .collect()
}
