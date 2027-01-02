use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

use deepwash_core::exec::reveal;
use deepwash_core::model::CancelToken;
use deepwash_core::providers::analyze::Marked;
use deepwash_core::scan::{BigFile, FolderEntry, Tree};

use super::news::{News, start_task};
use crate::commands::{ask_whether_it_may_go, start_exploration};
use crate::exit::Failure;
use crate::session::Session;
use crate::tui::explorer::{ExplorerNews, Listing, Walked};
use crate::tui::message::Message;

const WALK_THREAD: &str = "deepwash-explore";
const FOLDER_THREAD: &str = "deepwash-folder";
const GATE_THREAD: &str = "deepwash-gate";
const MANAGER_THREAD: &str = "deepwash-manager";
const SHORTEST_PAUSE: Duration = Duration::from_millis(150);
const PAUSE_FOR_EACH_WORK: u32 = 10;

#[derive(Clone)]
struct Shown {
    tree: Arc<Tree>,
    has_ended: Arc<AtomicBool>,
    is_whole: bool,
}

#[derive(Clone)]
pub struct Exploring {
    folder: Option<PathBuf>,
    sender: Sender<News>,
    shown: Arc<Mutex<Option<Shown>>>,
    latest_request: Arc<AtomicU64>,
    walking: CancelToken,
}

impl Exploring {
    pub fn new(folder: Option<PathBuf>, sender: Sender<News>) -> Self {
        Self {
            folder,
            sender,
            shown: Arc::default(),
            latest_request: Arc::default(),
            walking: CancelToken::new(),
        }
    }

    pub fn walk(&mut self, walk: u64, marked: Vec<Marked>) -> io::Result<()> {
        self.cancel();
        self.walking = CancelToken::new();
        let own = self.clone();
        let read = move || {
            let outcome = own.read_every_folder(walk, &marked);
            if !own.walking.is_cancelled() {
                own.send(ExplorerNews::Ended { walk, outcome });
            }
        };
        start_task(WALK_THREAD, self.sender.clone(), read).map(|_| ())
    }

    pub fn cancel(&self) {
        self.walking.cancel();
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

    pub fn ask_the_gate(&self, root: PathBuf, mark: Box<Marked>) -> io::Result<()> {
        let own = self.clone();
        let ask = move || {
            let say_that_it_waits = || own.send(ExplorerNews::GateWaits);
            let answer = ask_whether_it_may_go(&root, &mark, say_that_it_waits);
            own.send(ExplorerNews::Judged { mark, answer });
        };
        start_task(GATE_THREAD, self.sender.clone(), ask).map(|_| ())
    }

    fn read_every_folder(&self, walk: u64, marked: &[Marked]) -> Result<Walked, Failure> {
        let session = Session::open()?;
        let (walker, exploration) = start_exploration(self.folder.as_deref(), &session)?;
        let latest = Shown {
            tree: exploration.share_tree(),
            has_ended: Arc::default(),
            is_whole: false,
        };
        let tree = Arc::clone(&latest.tree);
        let root = tree.find_path(tree.root());
        if self.show_unless_a_whole_one_is_shown(&latest) {
            let root = root.clone();
            self.send(ExplorerNews::Started { walk, root });
        }
        let explored = walker.explore(exploration, &self.walking);
        latest.has_ended.store(true, Ordering::Release);
        let facts = tree.read(tree.root());
        let list = |files: &[BigFile]| {
            let entries = files.iter();
            let entries = entries.map(|file| FolderEntry::describe_big_file(file, &root));
            Listing::build(root.clone(), facts.size, facts.files, entries.collect())
        };
        let walked = Walked {
            largest: list(&explored.largest),
            oldest: list(&explored.oldest),
            marked: keep_unchanged(&tree, marked),
            root,
        };
        let mut shown = self.lock_shown();
        let whole = Shown {
            is_whole: true,
            ..latest
        };
        let earlier = (!self.walking.is_cancelled()).then(|| shown.replace(whole));
        drop(shown);
        drop(earlier);
        Ok(walked)
    }

    fn show_unless_a_whole_one_is_shown(&self, latest: &Shown) -> bool {
        let mut shown = self.lock_shown();
        if self.walking.is_cancelled() || shown.as_ref().is_some_and(|shown| shown.is_whole) {
            return false;
        }
        *shown = Some(latest.clone());
        true
    }

    fn follow_folder(&self, request: u64, folder: &Path) {
        let Some(Shown {
            tree, has_ended, ..
        }) = self.lock_shown().clone()
        else {
            return;
        };
        let listed = tree.list_entries_now(tree.find_nearest(folder));
        loop {
            let started = Instant::now();
            let is_the_last = has_ended.load(Ordering::Acquire);
            let listing = Listing::from(listed.join(&tree));
            if !self.is_latest(request) {
                return;
            }
            self.send(ExplorerNews::Opened { request, listing });
            if is_the_last {
                return;
            }
            let pause = started.elapsed() * PAUSE_FOR_EACH_WORK;
            thread::sleep(pause.max(SHORTEST_PAUSE));
        }
    }

    fn is_latest(&self, request: u64) -> bool {
        self.latest_request.load(Ordering::Acquire) == request
    }

    fn lock_shown(&self) -> MutexGuard<'_, Option<Shown>> {
        self.shown.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn send(&self, news: ExplorerNews) {
        let _ = self.sender.send(News::Message(Message::Explorer(news)));
    }
}

fn keep_unchanged(tree: &Tree, marked: &[Marked]) -> Vec<Marked> {
    let look_again = |mark: &&Marked| {
        let entry = tree.look_again(&mark.path);
        let latest = entry.and_then(|entry| Marked::describe(&mark.path, &entry).ok());
        latest.is_some_and(|latest| mark.is_unchanged(&latest))
    };
    marked.iter().filter(look_again).cloned().collect()
}

#[cfg(test)]
#[allow(
    clippy::disallowed_methods,
    reason = "tests change files inside their own temporary folder"
)]
mod tests;
