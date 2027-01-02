use std::path::Path;

use crate::model::Item;

pub trait Guard: Send + Sync {
    fn still_ok(&self, item: &Item) -> Result<(), String>;

    fn has_changed_on_the_way(&self, _item: &Item, _place: &Path) -> bool {
        false
    }
}
