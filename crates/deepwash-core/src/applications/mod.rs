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
pub(crate) use local_paths::{LocalPaths, NotLocal};
pub(crate) use macos::{find_agents, list_labels};
pub(crate) use names::{is_package_name, is_service_label, leave_out_architecture};
pub use sources::{list_installed, list_installed_with_times};
pub use times::TimeSpent;

#[cfg(all(test, unix))]
mod tests;
