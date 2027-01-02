use std::path::Path;
use std::sync::Arc;
use std::sync::mpsc::Sender;
use std::time::SystemTime;

use super::doubt::{Doubt, list_doubts_from_project};
use super::open_project::Activity;
use crate::model::{CancelToken, ScanEvent, Size};
use crate::providers::folder_reasons::describe_reasons;

pub struct PendingItem {
    pub id: String,
    pub shown_project: Arc<Path>,
    pub size: Size,
    pub last_used: Option<SystemTime>,
    pub has_known_doubts: bool,
    pub doubts: Vec<Doubt>,
    pub recent_days: u32,
    pub events: Sender<ScanEvent>,
    pub cancel: CancelToken,
}

impl PendingItem {
    pub fn announce(mut self, activity: Activity, project: &Path) {
        if self.cancel.is_cancelled() {
            return;
        }
        let not_shown = (*project != *self.shown_project).then_some(project);
        let now = SystemTime::now();
        let from_project = list_doubts_from_project(activity, not_shown, now, self.recent_days);
        self.doubts.extend(from_project);
        let _ = self.events.send(ScanEvent::Sized {
            id: self.id,
            size: self.size,
            last_used: self.last_used,
            preselected: !self.has_known_doubts && self.doubts.is_empty(),
            added_reasons: describe_reasons(&self.doubts),
        });
    }
}
