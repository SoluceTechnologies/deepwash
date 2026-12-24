mod config;
mod engines;
mod facts;
mod history;
mod mark;
mod painter;
mod plan;
mod removal;
mod stakes;

pub use config::describe_config;
pub use engines::{NOTHING_PASSES, name_engine, name_section, say_size_of};
pub use facts::{find_short_fact, list_facts};
pub use history::describe_history;
pub use mark::Mark;
pub use painter::{ColourClues, Painter};
pub use plan::{NOTHING_FOUND, describe_plan, describe_totals, explain_mark, say_hidden};
pub use removal::{describe_report, describe_result, name_outcome};
pub use stakes::describe_stakes;
