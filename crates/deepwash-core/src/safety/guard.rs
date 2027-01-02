use std::path::Path;

use crate::model::Item;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SecondLook {
    AsBefore,
    Changed,
    NotPossible,
}

pub trait Guard: Send + Sync {
    fn still_ok(&self, item: &Item) -> Result<(), String>;

    fn list_beginnings_of_only_copies(&self, _item: &Item) -> Vec<String> {
        Vec::new()
    }

    fn look_where_it_arrived(&self, _item: &Item, _place: &Path) -> SecondLook {
        SecondLook::AsBefore
    }
}
