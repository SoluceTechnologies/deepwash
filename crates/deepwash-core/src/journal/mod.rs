mod error;
mod files;
mod history;
mod line;
mod outcome;
mod records;
mod writer;

pub use error::JournalError;
pub use history::history;
pub use outcome::Outcome;
pub use records::{History, ItemRecord, RunRecord};
pub use writer::Journal;

#[cfg(test)]
mod tests;
