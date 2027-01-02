mod blockers;
mod choice;
mod context;
mod engine_items;
mod error;
mod excluded;
mod filling_trash;
mod free_space;
mod gone;
mod held_items;
mod live_states;
mod order;
mod overlap;
mod owner_items;
mod panics;
mod path_items;
mod recorder;
mod report;
mod rounds;
mod run;
mod services;
mod unfinished;
mod unticked;

pub use context::{ApplyContext, ApplyEvent};
pub use error::ApplyError;
#[cfg(test)]
pub(super) use owner_items::explain as explain_owner_error;
pub use report::{Report, StillThere};
pub use run::apply;

#[cfg(test)]
#[allow(
    clippy::disallowed_methods,
    reason = "tests move and create entries inside their own temporary folders"
)]
pub(crate) mod tests;
