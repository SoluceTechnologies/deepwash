use crate::model::Item;

pub trait Guard: Send + Sync {
    fn still_ok(&self, item: &Item) -> Result<(), String>;
}
