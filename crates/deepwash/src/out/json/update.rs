use deepwash_core::exec::InstallSource;
use deepwash_core::update::locate_page_of;
use serde::Serialize;

use crate::commands::UpdateReport;

#[derive(Debug, Serialize)]
pub struct UpdateEntry {
    pub installed: String,
    pub source: &'static str,
    pub newest: Option<String>,
    pub is_newer: Option<bool>,
    pub command: Option<String>,
    pub page: Option<String>,
}

impl From<&UpdateReport> for UpdateEntry {
    fn from(report: &UpdateReport) -> Self {
        let source = match &report.program.source {
            Ok(InstallSource::Homebrew(_)) => "homebrew",
            Ok(InstallSource::Cargo(_)) => "cargo",
            Ok(InstallSource::Apt) => "apt",
            Ok(InstallSource::AnotherPackage(_)) => "another_package",
            Ok(InstallSource::ByHand) => "by_hand",
            Err(_) => "unknown",
        };
        let newest = report.newest.as_ref();
        Self {
            installed: report.installed.to_string(),
            source,
            newest: newest.map(ToString::to_string),
            is_newer: newest.map(|_| report.find_newer().is_some()),
            command: report.write_command(),
            page: newest.map(locate_page_of),
        }
    }
}
