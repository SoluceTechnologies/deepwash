use std::path::{Path, PathBuf};

use deepwash_core::model::Tool;
use deepwash_core::sanitize::clean_text;

use super::App;
use crate::exit::Failure;
use crate::tui::message::{Effect, Scanned, Stage};
use crate::tui::text;

impl App {
    pub(super) fn finish_scan(
        &mut self,
        tool: Tool,
        result: Result<Scanned, Failure>,
    ) -> Vec<Effect> {
        let list = self.list_of_mut(tool);
        let changed = list.finish_scan(result);
        let frees_space = Tool::IN_THE_OVERVIEW.contains(&tool);
        if frees_space
            && list.is_ready()
            && !list.is_outdated
            && list.findings.why_nothing_may_go.is_none()
        {
            let size = list.could_be_freed.size;
            let now = self.tell_time();
            self.overview.remember_total(tool, size, now);
        }
        if !changed.is_empty() {
            let warning = text::say_changed_ticks(&changed);
            self.list_of_mut(tool).add_warning(warning.clone());
            if self.stage == Stage::List && self.screen.find_tool() == Some(tool) {
                self.warn(warning);
            }
        }
        if self.list_of(tool).is_outdated {
            return self.start_scan_of(tool);
        }
        Vec::new()
    }

    pub(super) fn report_kept(&mut self, path: &Path, result: Result<PathBuf, String>) {
        let place = self.keeping.iter().position(|(kept, _)| kept == path);
        let others = place.map_or(0, |place| self.keeping.swap_remove(place).1);
        let path = clean_text(path.as_os_str());
        match result {
            Ok(file) => {
                let kept = text::say_kept(&path, &clean_text(file.as_os_str()));
                self.tell(text::add_what_is_unticked_along(kept, others));
            }
            Err(problem) => {
                let problem = text::say_not_written_as_kept(&path, &problem);
                self.warn(text::add_what_is_unticked_along(problem, others));
            }
        }
    }
}
