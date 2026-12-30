use std::sync::{Arc, Mutex, OnceLock};
use std::time::SystemTime;

use super::installed_software::is_hidden;
use crate::platform::{DirEntryMeta, Kind};
use crate::scan::locking::lock;

const ENDINGS_WRITTEN_BY_TOOLS: [&str; 2] = [".log", ".tsbuildinfo"];
const FOLDER_VIEW_ON_WINDOWS: &str = "Thumbs.db";

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct Activity {
    pub newest: Option<SystemTime>,
    pub has_unread_part: bool,
}

impl Activity {
    fn join(self, other: Self) -> Self {
        Self {
            newest: self.newest.max(other.newest),
            has_unread_part: self.has_unread_part || other.has_unread_part,
        }
    }
}

pub type FinalActivity = Arc<OnceLock<Activity>>;

pub struct OpenProject {
    seen: Mutex<Activity>,
    around: Option<Arc<OpenProject>>,
    result: FinalActivity,
}

impl OpenProject {
    pub fn start_inside(around: Option<Arc<Self>>) -> Arc<Self> {
        Arc::new(Self {
            seen: Mutex::default(),
            around,
            result: FinalActivity::default(),
        })
    }

    pub fn promise_activity(&self) -> FinalActivity {
        self.result.clone()
    }

    pub fn look_at(&self, listing: &[DirEntryMeta]) {
        let files = listing.iter().filter(|entry| is_own_file(entry));
        self.add(Activity {
            newest: files.map(|file| file.meta.modified).max(),
            has_unread_part: false,
        });
    }

    pub fn note_unread_part(&self) {
        self.add(Activity {
            newest: None,
            has_unread_part: true,
        });
    }

    fn add(&self, activity: Activity) {
        let mut seen = lock(&self.seen);
        *seen = seen.join(activity);
    }

    fn close(&self) {
        let seen = *lock(&self.seen);
        if let Some(around) = &self.around {
            around.add(seen);
        }
        let _ = self.result.set(seen);
    }
}

impl Drop for OpenProject {
    fn drop(&mut self) {
        self.close();
        let mut around = self.around.take();
        while let Some(mut project) = around.and_then(Arc::into_inner) {
            project.close();
            around = project.around.take();
        }
    }
}

fn is_own_file(entry: &DirEntryMeta) -> bool {
    let name = entry.name.as_encoded_bytes();
    let mut endings = ENDINGS_WRITTEN_BY_TOOLS.iter();
    entry.meta.kind == Kind::File
        && !is_hidden(&entry.name)
        && entry.name != FOLDER_VIEW_ON_WINDOWS
        && !endings.any(|ending| name.ends_with(ending.as_bytes()))
}
