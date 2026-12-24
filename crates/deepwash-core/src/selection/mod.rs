mod containment;
mod error;
mod exclusion;
mod lookup;
mod refusal;
mod tickable;
mod ticked_items;

pub use error::SelectionError;
pub use ticked_items::Selection;

#[cfg(test)]
mod tests;
