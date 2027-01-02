use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::mpsc::Sender;

use super::provider::{Caches, MEASURE_THREAD, MEASURES_AT_ONCE};
use super::survey::Survey;
use crate::model::{CancelToken, ProviderError, ScanEvent};
use crate::parallel::share_between_threads;
use crate::providers::folder_reasons::stop_if_cancelled;

impl Caches {
    pub(super) fn report_folders(
        &self,
        survey: &Survey,
        offered: &[PathBuf],
        unreadable: &mut HashSet<PathBuf>,
        cancel: &CancelToken,
        events: &Sender<ScanEvent>,
    ) -> Result<(), ProviderError> {
        let mounts = self.walker.mounts();
        let folders = survey.find_folders_to_report(self.rules, offered, mounts, unreadable);
        let smallest = survey.surroundings.smallest_unknown_folder;
        share_between_threads(&folders, MEASURES_AT_ONCE, MEASURE_THREAD, &|_, folder| {
            let measured = self.walker.measure(&folder.path, cancel);
            if cancel.is_cancelled() {
                return;
            }
            if let Some(item) = folder.describe(&measured, smallest) {
                let _ = events.send(ScanEvent::Item(item));
            }
        });
        stop_if_cancelled(cancel)
    }
}
