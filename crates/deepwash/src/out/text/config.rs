use std::path::{Path, PathBuf};

use deepwash_core::sanitize::escape_text;

use crate::commands::ConfigReport;

pub fn describe_config(report: &ConfigReport) -> String {
    let config = report.config;
    let origin = if report.file_exists {
        ""
    } else {
        " (does not exist, so every value is the default one)"
    };
    let threads = config
        .threads
        .map_or("one per processor core".into(), |threads| {
            threads.to_string()
        });
    format!(
        "Settings file: {}{origin}\nHistory folder: {}\n\nValues in use:\n  keep = {}\n  purge_paths = {}\n  recent_days = {}\n  stopped_days = {}\n  cache_days = {}\n  threads = {threads}\n  theme = {}\n  reduced_motion = {}\n",
        show(report.file),
        show(report.history_folder),
        show_all(&config.keep),
        show_all(&config.purge_paths),
        config.recent_days,
        config.stopped_days,
        config.cache_days,
        report.name_theme(),
        config.reduced_motion,
    )
}

fn show(path: &Path) -> String {
    escape_text(path.as_os_str())
}

fn show_all(paths: &[PathBuf]) -> String {
    let shown: Vec<String> = paths
        .iter()
        .map(|path| format!("'{}'", show(path)))
        .collect();
    format!("[{}]", shown.join(", "))
}
