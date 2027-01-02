mod candidate;
mod contents;
mod doubt;
mod file_names;
mod first_name;
mod folder_listing;
mod git;
mod git_ignored;
mod git_work_tree;
mod guard;
mod install_records;
mod installed_software;
mod item;
mod judge;
mod npm_record;
mod objection;
mod open_cache;
mod open_project;
mod pending_item;
mod place;
mod pnpm_record;
mod project_files;
mod provider;
mod roots;
mod rule;
mod rule_table;
mod survey;
mod unnamed_packages;
mod version_control;
mod workspace;

pub use guard::ProjectGuard;
pub(super) use project_files::is_project;
pub use provider::Projects;
pub use roots::default_roots;
#[cfg(test)]
pub(crate) use rule_table::RULES;
pub(super) use version_control::{find_working_copy, is_repository};

#[cfg(test)]
#[allow(
    clippy::disallowed_methods,
    reason = "tests build projects, repositories and programs in their own temporary folders"
)]
mod tests;
