use crate::model::{Item, Plan};
use crate::sanitize::clean_text;

pub(super) fn find_item<'a>(plan: &'a Plan, id: &str) -> Result<&'a Item, String> {
    plan.items
        .iter()
        .find(|item| item.id == id)
        .ok_or_else(|| format!("no item with id {}", clean_text(id.as_ref())))
}
