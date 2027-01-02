use crate::model::Item;

pub trait Guard: Send + Sync {
    fn still_ok(&self, item: &Item) -> Result<(), String>;

    fn list_beginnings_of_only_copies(&self, _item: &Item) -> Vec<String> {
        Vec::new()
    }
}
