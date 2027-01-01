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
mod windows;

pub use application::{Application, Locked, Marking, Source};
pub use identifier::{Identifier, PackageName, RegistryKey, RegistryView};
pub use installed::{Installed, SourceProblem};
pub use sources::list_installed;

#[cfg(all(test, unix))]
mod tests;
