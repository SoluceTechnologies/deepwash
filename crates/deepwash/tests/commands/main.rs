mod active_projects;
mod analyze;
#[cfg(target_os = "linux")]
mod answering;
mod choices;
mod clean;
mod clean_document;
#[cfg(target_os = "linux")]
mod clean_running;
mod closed_pipe;
mod docker;
mod environment;
mod filters;
#[cfg(target_os = "linux")]
mod full_disk;
#[cfg(any(target_os = "linux", target_os = "macos"))]
mod guarded_script;
mod help;
mod history;
#[cfg(any(target_os = "linux", target_os = "macos"))]
mod interface;
#[cfg(unix)]
mod interruption;
mod json;
mod last_totals;
mod legacy;
mod names;
mod nested;
mod overview;
mod purge;
mod readme;
mod refusals;
mod rules;
mod saved_nowhere;
mod status;
#[cfg(target_os = "linux")]
mod sudo;
mod support;
#[cfg(target_os = "linux")]
mod terminal;
