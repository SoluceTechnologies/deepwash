use std::path::{Path, PathBuf};

use deepwash_core::model::Tool;
use deepwash_core::sanitize::clean_text;

use super::App;
use crate::exit::Failure;
use crate::tui::message::{Scanned, Stage};
use crate::tui::text;

impl App {
    pub(super) fn finish_scan(&mut self, tool: Tool, result: Result<Scanned, Failure>) {
        let list = self.list_of_mut(tool);
        let changed = list.finish_scan(result);
        if changed.is_empty() {
            return;
        }
        let warning = text::say_changed_since(&changed);
        list.add_warning(warning.clone());
        if self.stage == Stage::List && self.screen.find_tool() == Some(tool) {
            self.warn(warning);
        }
    }

    pub(super) fn report_kept(&mut self, path: &Path, result: Result<PathBuf, String>) {
        let path = clean_text(path.as_os_str());
        match result {
            Ok(file) => self.tell(text::say_kept(&path, &clean_text(file.as_os_str()))),
            Err(problem) => self.warn(text::say_not_written_as_kept(&path, &problem)),
        }
    }
}
