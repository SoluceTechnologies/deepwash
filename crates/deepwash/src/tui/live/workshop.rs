use std::io;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;

use deepwash_core::exec::OwnerTools;
use deepwash_core::model::{CancelToken, Tool};
use deepwash_core::sanitize::clean_text;

use super::exploring::Exploring;
use super::news::{News, start_task};
use super::panics::panic_when_a_test_asks;
use super::reporter::Reporter;
use super::tasks::{Tasks, keep, read_history};
use super::watching::Watching;
use crate::tool_map::ToolMap;
use crate::tui::history::ReadHistory;
use crate::tui::message::{Approved, Message, Screen};
use crate::tui::opening::Opening;
use crate::tui::text;

const SCAN_THREAD: &str = "deepwash-scan";
const REMOVAL_THREAD: &str = "deepwash-removal";
const DISK_THREAD: &str = "deepwash-disk";
const HISTORY_THREAD: &str = "deepwash-history";
const KEEP_THREAD: &str = "deepwash-keep";

type Kept = Option<(PathBuf, Result<(), String>)>;

pub struct Workshop {
    tasks: Arc<Tasks>,
    sender: Sender<News>,
    pub exploring: Exploring,
    pub watching: Watching,
    removal: CancelToken,
    has_scanned: ToolMap<Arc<AtomicBool>>,
    keeping: Vec<JoinHandle<Kept>>,
}

impl Workshop {
    pub fn new(opening: Opening, sender: Sender<News>) -> Self {
        Self {
            tasks: Arc::new(Tasks {
                arguments: opening.arguments,
                engines: Mutex::default(),
                keeps_totals: opening.start == Screen::Overview,
            }),
            exploring: Exploring::new(opening.explored_folder, sender.clone()),
            watching: Watching::new(opening.interval, sender.clone()),
            sender,
            removal: CancelToken::new(),
            has_scanned: ToolMap::build(|_| Arc::default()),
            keeping: Vec::new(),
        }
    }

    fn open_reporter(&self, tool: Tool) -> Reporter {
        let sender = self.sender.clone();
        Reporter { tool, sender }
    }

    pub fn start_scan(&self, tool: Tool) -> io::Result<()> {
        let tasks = Arc::clone(&self.tasks);
        let mut reporter = self.open_reporter(tool);
        let has_scanned = Arc::clone(self.has_scanned.of(tool));
        let scan = move || {
            panic_when_a_test_asks("scan");
            let is_first = !has_scanned.load(Ordering::SeqCst);
            let result = tasks.scan(&mut reporter, is_first, &CancelToken::new());
            has_scanned.fetch_or(result.is_ok(), Ordering::SeqCst);
            let found = result.as_ref().ok();
            let found = found.filter(|scanned| {
                let frees_space = Tool::IN_THE_OVERVIEW.contains(&tool);
                frees_space && !scanned.findings.is_nothing_removable
            });
            let found = found.map(|scanned| scanned.could_be_freed);
            reporter.send(Message::ScanDone(tool, result));
            if let Some(found) = found {
                tasks.save_total(tool, found.size);
            }
        };
        start_task(SCAN_THREAD, self.sender.clone(), scan).map(|_| ())
    }

    pub fn read_disk(&self) -> io::Result<()> {
        let tasks = Arc::clone(&self.tasks);
        let sender = self.sender.clone();
        let read = move || {
            let news = tasks.read_disk();
            let _ = sender.send(News::Message(Message::DiskRead(news)));
        };
        start_task(DISK_THREAD, self.sender.clone(), read).map(|_| ())
    }

    pub fn read_history(&self) -> io::Result<()> {
        let sender = self.sender.clone();
        let read = move || {
            let _ = sender.send(News::Message(Message::HistoryRead(read_history())));
        };
        start_task(HISTORY_THREAD, self.sender.clone(), read).map(|_| ())
    }

    pub fn forget(&self, history: ReadHistory) -> io::Result<()> {
        start_task(HISTORY_THREAD, self.sender.clone(), move || drop(history)).map(|_| ())
    }

    pub fn start_removal(
        &mut self,
        approved: Approved,
        owner_tools: OwnerTools,
        cancel: CancelToken,
    ) -> io::Result<()> {
        self.removal = cancel;
        let cancel = self.removal.clone();
        let tasks = Arc::clone(&self.tasks);
        let mut reporter = self.open_reporter(approved.tool);
        let remove = move || {
            let result = tasks.remove(&approved, &owner_tools, &mut reporter, &cancel);
            drop(approved);
            reporter.send(Message::Applied(result));
        };
        start_task(REMOVAL_THREAD, self.sender.clone(), remove).map(|_| ())
    }

    pub fn cancel_removal(&self) {
        self.removal.cancel();
    }

    pub fn start_keeping(&mut self, path: PathBuf) -> io::Result<()> {
        let sender = self.sender.clone();
        let write = move || {
            let result = keep(&path);
            let outcome = result.as_ref().map(|_| ()).map_err(Clone::clone);
            let _ = sender.send(News::Message(Message::Kept(path.clone(), result)));
            (path, outcome)
        };
        let task = start_task(KEEP_THREAD, self.sender.clone(), write)?;
        self.keeping.push(task);
        Ok(())
    }

    pub fn finish_keeping(&mut self) -> Vec<String> {
        let kept = self.keeping.drain(..);
        let kept = kept.filter_map(|task| task.join().ok().flatten());
        let problems = kept.filter_map(|(path, outcome)| {
            let path = clean_text(path.as_os_str());
            Some(text::say_not_kept(&path, &outcome.err()?))
        });
        problems.collect()
    }
}
