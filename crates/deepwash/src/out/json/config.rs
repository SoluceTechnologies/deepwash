use std::path::PathBuf;

use deepwash_core::sanitize::escape_text;
use serde::Serialize;

use crate::commands::ConfigReport;

#[derive(Debug, Serialize)]
pub struct ConfigEntry {
    pub file: String,
    pub file_exists: bool,
    pub history_folder: String,
    pub keep: Vec<String>,
    pub purge_paths: Vec<String>,
    pub recent_days: u32,
    pub stopped_days: u32,
    pub cache_days: u32,
    pub threads: Option<usize>,
    pub theme: &'static str,
    pub reduced_motion: bool,
}

impl From<&ConfigReport<'_>> for ConfigEntry {
    fn from(report: &ConfigReport) -> Self {
        let config = report.config;
        let show_all = |paths: &[PathBuf]| {
            let paths = paths.iter();
            paths.map(|path| escape_text(path.as_os_str())).collect()
        };
        Self {
            file: escape_text(report.file.as_os_str()),
            file_exists: report.file_exists,
            history_folder: escape_text(report.history_folder.as_os_str()),
            keep: show_all(&config.keep),
            purge_paths: show_all(&config.purge_paths),
            recent_days: config.recent_days,
            stopped_days: config.stopped_days,
            cache_days: config.cache_days,
            threads: config.threads,
            theme: report.name_theme(),
            reduced_motion: config.reduced_motion,
        }
    }
}
