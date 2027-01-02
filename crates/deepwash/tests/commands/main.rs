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
#[cfg(unix)]
mod elevated;
#[cfg(target_os = "linux")]
mod elevated_as_root;
#[cfg(target_os = "macos")]
mod elevated_on_macos;
mod environment;
mod families;
mod filters;
#[cfg(target_os = "linux")]
mod full_disk;
#[cfg(any(target_os = "linux", target_os = "macos"))]
mod guarded_script;
mod help;
mod history;
mod installer;
#[cfg(any(target_os = "linux", target_os = "macos"))]
mod interface;
#[cfg(unix)]
mod interruption;
mod json;
mod last_totals;
mod legacy;
#[cfg(target_os = "linux")]
mod made_up_system;
mod names;
mod nested;
#[cfg(target_os = "linux")]
mod optimize;
mod overlaps;
mod overview;
#[cfg(target_os = "linux")]
mod owner;
#[cfg(target_os = "linux")]
mod owner_goes_on;
#[cfg(target_os = "linux")]
mod owner_password;
#[cfg(target_os = "linux")]
mod owner_secrets;
mod purge;
mod readme;
mod refusals;
mod remove;
#[cfg(target_os = "linux")]
mod remove_package;
mod rules;
mod saved_nowhere;
mod status;
#[cfg(target_os = "linux")]
mod sudo;
mod support;
#[cfg(target_os = "linux")]
mod terminal;
#[cfg(target_os = "linux")]
mod touch_id;
mod touch_id_elsewhere;
mod trash;
#[cfg(target_os = "linux")]
mod uninstall;
#[cfg(target_os = "linux")]
mod update;
