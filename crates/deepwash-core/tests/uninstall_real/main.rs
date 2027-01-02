#![allow(
    clippy::disallowed_methods,
    reason = "asks the package managers of a throwaway machine what is installed"
)]

#[cfg(target_os = "linux")]
mod installed;
#[cfg(not(target_os = "linux"))]
mod on_another_system;
mod removal;
mod throwaway;
#[cfg(target_os = "linux")]
mod watched;
#[cfg(target_os = "linux")]
mod with_a_package_manager;
