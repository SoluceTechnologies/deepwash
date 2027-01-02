mod book;
mod cache_names;
mod elevated_places;
mod error;
mod family;
mod files;
mod format;
mod path_overlap;
mod path_pattern;
mod path_reach;
mod place;
mod read_rule;
mod rule;
mod rule_file;
mod template;
mod words;

pub use book::RuleBook;
pub(crate) use cache_names::may_hold_data;
pub use error::{PathProblem, RuleError, RuleProblem};
pub use family::Family;
pub use path_pattern::{Component, PathPattern, Start};
pub use place::{MovedBy, Place};
pub use rule::{Rule, Versions};

#[cfg(test)]
mod tests;
