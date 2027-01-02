mod error;
mod files;
mod history;
mod line;
mod outcome;
mod records;
mod writer;

pub use error::JournalError;
pub(crate) use files::list_journal_files;
pub use history::history;
pub use outcome::Outcome;
pub use records::{History, ItemRecord, RunRecord};
pub use writer::Journal;

#[cfg(test)]
#[allow(
    clippy::disallowed_methods,
    reason = "tests make files of a chosen length in their own temporary folder"
)]
mod tests;
