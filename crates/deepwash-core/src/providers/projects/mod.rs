mod candidate;
mod contents;
mod default_roots;
mod doubt;
mod file_names;
mod first_name;
mod folder_listing;
mod git;
mod git_ignored;
mod git_work_tree;
mod guard;
mod index_entries;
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
mod unsaved_work;
mod unsaved_work_error;
mod version_control;
mod workspace;

pub use default_roots::{DefaultRoots, find_default_roots};
pub(super) use folder_listing::list_folder;
pub use guard::ProjectGuard;
pub(super) use project_files::{find_unread_project_file, is_project};
pub use provider::Projects;
#[cfg(test)]
pub(crate) use rule_table::RULES;
pub(super) use unsaved_work::refuse_unsaved_work;
pub(super) use version_control::{find_working_copy, is_repository};

#[cfg(test)]
#[allow(
    clippy::disallowed_methods,
    reason = "tests build projects, repositories and programs in their own temporary folders"
)]
mod tests;
