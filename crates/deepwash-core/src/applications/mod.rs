mod application;
mod fields;
mod identifier;
mod installed;
mod linux;
mod local_paths;
mod machine;
mod macos;
mod names;
mod sources;
mod times;
mod windows;

pub use application::{Application, Locked, Marking, Source};
pub use identifier::{Identifier, PackageName, RegistryKey, RegistryView};
pub use installed::{Installed, SourceProblem, TraceKind};
pub(crate) use linux::{find_key, find_package_of, find_program, find_row};
pub(crate) use local_paths::{LocalPaths, NotLocal};
pub(crate) use machine::Ask;
pub(crate) use macos::{
    find_agents, find_agents_without_their_program, find_main_program, list_labels, read_agent,
};
pub(crate) use names::{
    is_package_name, is_product_code, is_service_label, is_store_package, leave_out_architecture,
};
pub(crate) use sources::list_installed_and_tell;
pub use sources::{list_installed, list_installed_with_times};
pub use times::TimeSpent;
pub(crate) use times::Times;
#[cfg(windows)]
pub(crate) use windows::{find_registered, is_registered};

#[cfg(all(test, unix))]
mod tests;
