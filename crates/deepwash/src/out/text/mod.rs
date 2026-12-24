mod config;
mod engines;
mod history;
mod mark;
mod painter;
mod plan;
mod removal;
mod stakes;

pub use config::describe_config;
pub use engines::name_engine;
pub use history::describe_history;
pub use painter::{ColourClues, Painter};
pub use plan::describe_plan;
pub use removal::{describe_report, describe_result};
pub use stakes::describe_stakes;
