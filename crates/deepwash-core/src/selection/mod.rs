mod containment;
mod error;
mod exclusion;
mod lookup;
mod refusal;
mod staying;
mod tickable;
mod ticked_items;
mod ticks;

pub use error::SelectionError;
pub use ticked_items::Selection;
pub use ticks::Ticks;

#[cfg(test)]
mod tests;
