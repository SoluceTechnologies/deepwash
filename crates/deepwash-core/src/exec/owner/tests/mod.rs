mod answers;
#[cfg(unix)]
mod environment;
mod fits;
#[cfg(target_os = "linux")]
pub mod fixtures;
#[cfg(target_os = "linux")]
mod hostile_places;
#[cfg(target_os = "linux")]
mod outputs;
#[cfg(target_os = "linux")]
mod programs;
#[cfg(windows)]
mod recycle_bin;
mod registered;
mod removal_answers;
#[cfg(target_os = "linux")]
mod removal_questions;
mod removals;
#[cfg(target_os = "linux")]
mod rights;
#[cfg(target_os = "linux")]
mod root_sessions;
#[cfg(target_os = "linux")]
mod running;
#[cfg(target_os = "macos")]
mod services;
#[cfg(target_os = "linux")]
mod settings;
mod table;
mod words;
