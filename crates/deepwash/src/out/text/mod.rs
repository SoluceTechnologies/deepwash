mod config;
mod history;
mod painter;
mod plan;
mod removal;

pub use config::describe_config;
pub use history::describe_history;
pub use painter::{ColourClues, Painter};
pub use plan::describe_plan;
pub use removal::{describe_report, describe_result};
