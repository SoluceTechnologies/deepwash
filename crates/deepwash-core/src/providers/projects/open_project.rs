use std::mem;
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::SystemTime;

use super::installed_software::is_hidden;
use super::pending_item::PendingItem;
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

pub struct OpenProject {
    seen: Mutex<Activity>,
    end: Arc<ProjectEnd>,
}

impl OpenProject {
    pub fn start(folder: &Path) -> Arc<Self> {
        Arc::new(Self {
            seen: Mutex::default(),
            end: Arc::new(ProjectEnd {
                folder: folder.into(),
                progress: Mutex::new(Progress::Open(Vec::new())),
            }),
        })
    }

    pub fn watch_end(&self) -> Arc<ProjectEnd> {
        self.end.clone()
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
}

impl Drop for OpenProject {
    fn drop(&mut self) {
        self.end.close(*lock(&self.seen));
    }
}

pub struct ProjectEnd {
    folder: Arc<Path>,
    progress: Mutex<Progress>,
}

enum Progress {
    Open(Vec<PendingItem>),
    Closed(Activity),
}

impl ProjectEnd {
    pub fn announce(&self, item: PendingItem) {
        let activity = match &mut *lock(&self.progress) {
            Progress::Open(waiting) => return waiting.push(item),
            Progress::Closed(activity) => *activity,
        };
        item.announce(activity, &self.folder);
    }

    fn close(&self, activity: Activity) {
        let before = mem::replace(&mut *lock(&self.progress), Progress::Closed(activity));
        if let Progress::Open(waiting) = before {
            for item in waiting {
                item.announce(activity, &self.folder);
            }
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
