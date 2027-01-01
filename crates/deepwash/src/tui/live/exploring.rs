use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

use deepwash_core::exec::reveal;
use deepwash_core::model::{CancelToken, Size};
use deepwash_core::platform::metadata;
use deepwash_core::scan::{BigFile, EntryKind, FolderEntry, Tree, Walker};

use super::news::{News, start_task};
use crate::commands::start_exploration;
use crate::exit::Failure;
use crate::session::Session;
use crate::tui::explorer::{ExplorerNews, Listing, Walked};
use crate::tui::message::Message;

const WALK_THREAD: &str = "deepwash-explore";
const FOLDER_THREAD: &str = "deepwash-folder";
const MANAGER_THREAD: &str = "deepwash-manager";
const SHORTEST_PAUSE: Duration = Duration::from_millis(150);
const PAUSE_FOR_EACH_WORK: u32 = 10;

#[derive(Clone)]
struct Walk {
    tree: Arc<Tree>,
    walker: Arc<Walker>,
    has_ended: Arc<AtomicBool>,
}

#[derive(Clone)]
pub struct Exploring {
    folder: Option<PathBuf>,
    sender: Sender<News>,
    shown: Arc<Mutex<Option<Walk>>>,
    latest_request: Arc<AtomicU64>,
}

impl Exploring {
    pub fn new(folder: Option<PathBuf>, sender: Sender<News>) -> Self {
        Self {
            folder,
            sender,
            shown: Arc::default(),
            latest_request: Arc::default(),
        }
    }

    pub fn walk(&self) -> io::Result<()> {
        let own = self.clone();
        let walk = move || {
            let walked = own.read_every_folder();
            own.send(ExplorerNews::Ended(walked));
        };
        start_task(WALK_THREAD, self.sender.clone(), walk).map(|_| ())
    }

    pub fn open(&self, request: u64, folder: PathBuf) -> io::Result<()> {
        self.latest_request.store(request, Ordering::Release);
        let own = self.clone();
        let open = move || own.follow_folder(request, &folder);
        start_task(FOLDER_THREAD, self.sender.clone(), open).map(|_| ())
    }

    pub fn reveal(&self, path: PathBuf) -> io::Result<()> {
        let own = self.clone();
        let show = move || {
            let outcome = reveal(&path).map_err(|error| error.to_string());
            own.send(ExplorerNews::Revealed(outcome));
        };
        start_task(MANAGER_THREAD, self.sender.clone(), show).map(|_| ())
    }

    fn read_every_folder(&self) -> Result<Walked, Failure> {
        let session = Session::open()?;
        let (walker, exploration) = start_exploration(self.folder.as_deref(), &session)?;
        let walk = Walk {
            tree: exploration.share_tree(),
            walker,
            has_ended: Arc::default(),
        };
        let root = walk.tree.find_path(walk.tree.root());
        let is_first = self.lock_shown().is_none();
        if is_first {
            *self.lock_shown() = Some(walk.clone());
            self.send(ExplorerNews::Started(root.clone()));
        }
        let explored = walk.walker.explore(exploration, &CancelToken::new());
        walk.has_ended.store(true, Ordering::Release);
        let facts = walk.tree.read(walk.tree.root());
        let list = |files: &[BigFile]| {
            let entries = files.iter().filter_map(|file| look_at(&root, file));
            Listing::build(root.clone(), facts.size, facts.files, entries.collect())
        };
        let walked = Walked {
            largest: list(&explored.largest),
            oldest: list(&explored.oldest),
            is_complete: explored.is_complete,
        };
        let earlier = self.lock_shown().replace(walk);
        drop(earlier);
        Ok(walked)
    }

    fn follow_folder(&self, request: u64, folder: &Path) {
        let Some(walk) = self.lock_shown().clone() else {
            return;
        };
        let found = walk.tree.find_nearest(folder);
        let listed = walk.walker.list_entries(&walk.tree.find_path(found));
        loop {
            let started = Instant::now();
            let has_ended = walk.has_ended.load(Ordering::Acquire);
            let listing = Listing::from(listed.join(&walk.tree, found));
            if !self.is_latest(request) {
                return;
            }
            self.send(ExplorerNews::Opened { request, listing });
            if has_ended {
                return;
            }
            let pause = started.elapsed() * PAUSE_FOR_EACH_WORK;
            thread::sleep(pause.max(SHORTEST_PAUSE));
        }
    }

    fn is_latest(&self, request: u64) -> bool {
        self.latest_request.load(Ordering::Acquire) == request
    }

    fn lock_shown(&self) -> MutexGuard<'_, Option<Walk>> {
        self.shown.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn send(&self, news: ExplorerNews) {
        let _ = self.sender.send(News::Message(Message::Explorer(news)));
    }
}

fn look_at(root: &Path, file: &BigFile) -> Option<FolderEntry> {
    let shown = metadata(&file.path).ok()?;
    Some(FolderEntry {
        name: file.path.strip_prefix(root).ok()?.as_os_str().into(),
        id: None,
        kind: EntryKind::File,
        size: Size::Exact(file.size),
        files: 0,
        newest: Some(file.modified),
        holds_shared_files: shown.links.is_some_and(|names| names > 1),
        shown: Some(shown),
    })
}
