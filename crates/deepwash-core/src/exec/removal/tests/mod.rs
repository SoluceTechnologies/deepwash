mod deep;
mod emptying;
pub mod fixtures;
mod folders;
mod interference;
mod late_names;
mod races;
mod refusals;
#[cfg(target_os = "linux")]
mod trash_order;

#[cfg(unix)]
mod links;
#[cfg(unix)]
mod permissions;
#[cfg(unix)]
mod races_on_unix;
#[cfg(windows)]
mod windows;
#[cfg(windows)]
mod windows_in_use;
#[cfg(target_os = "linux")]
mod without_openat2;
