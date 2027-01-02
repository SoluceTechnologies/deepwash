#[cfg(target_os = "linux")]
mod fixtures;
#[cfg(target_os = "linux")]
mod forecast;
#[cfg(target_os = "linux")]
mod freedesktop;
#[cfg(target_os = "linux")]
mod mounts;
#[cfg(target_os = "linux")]
mod places;
#[cfg(target_os = "linux")]
mod races;
#[cfg(any(target_os = "macos", windows))]
mod real_trash;
#[cfg(target_os = "macos")]
mod real_trash_of_macos;
#[cfg(windows)]
mod real_trash_of_windows;
#[cfg(target_os = "linux")]
mod refusals;
mod targets;
