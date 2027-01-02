mod guard;
mod item;
mod provider;

pub use guard::UpkeepGuard;
pub use item::{
    ANSWER, CHANGES, DELETES, FOUND, SHOWS_MORE, SOURCE, Usefulness, WHY, find_upkeep_detail,
    is_upkeep_report, rank_upkeep, read_need,
};
pub use provider::Upkeep;

#[cfg(target_os = "linux")]
#[cfg(test)]
#[allow(
    clippy::disallowed_methods,
    reason = "tests replace folders and programs inside their own temporary folder"
)]
mod tests;
