mod containment;
mod error;
mod lookup;
mod refusal;
mod tickable;
mod ticked_items;

pub use error::SelectionError;
pub use ticked_items::Selection;

#[cfg(test)]
mod tests;
