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
pub(crate) use macos::{find_agents, read_agent};
pub(crate) use names::{is_debian_package, is_pacman_package, leave_out_architecture};
pub use sources::{list_installed, list_installed_with_times};
pub use times::TimeSpent;

#[cfg(all(test, unix))]
mod tests;
