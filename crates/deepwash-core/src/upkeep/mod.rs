mod answer;
mod checks;
mod computer;
mod finding;
mod run;
mod table;
mod task;

pub use finding::{Finding, Need};
pub use run::check_upkeep;
pub(crate) use run::{check_one_task, find_position};
pub use task::{UpkeepAction, UpkeepTask};

#[cfg(all(test, unix))]
mod tests;
