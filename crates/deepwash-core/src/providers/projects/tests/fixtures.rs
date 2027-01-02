use std::fs::{self, File};
use std::path::{Path, PathBuf};
use std::sync::{Arc, mpsc};
use std::time::{Duration, SystemTime};

use tempfile::TempDir;

use crate::config::Config;
use crate::model::{CancelToken, Filters, Item, Provider, Risk, ScanEvent, State, Weight};
use crate::platform::resolve_path;
use crate::providers::projects::{ProjectGuard, Projects};
use crate::safety::Guard;
use crate::safety::tests::fixtures::create_mount_table;
use crate::scan::Walker;
use crate::test_git::run_git;

pub const CACHE_TAG: &str = "Signature: 8a477f597d28d172789f06886806bc55\n# cache\n";
const ONE_DAY: Duration = Duration::from_secs(24 * 60 * 60);

pub struct Workshop {
    _sandbox: TempDir,
    pub home: PathBuf,
    pub extra_names: Vec<String>,
}

#[derive(Debug, Default)]
pub struct Found {
    pub items: Vec<Item>,
    pub notes: Vec<String>,
    pub is_incomplete: bool,
}

impl Workshop {
    pub fn new() -> Self {
        let sandbox = TempDir::new().unwrap();
        let home = resolve_path(sandbox.path()).unwrap().join("home");
        fs::create_dir_all(home.join("work")).unwrap();
        Self {
            _sandbox: sandbox,
            home,
            extra_names: Vec::new(),
        }
    }

    pub fn path(&self, relative: &str) -> PathBuf {
        self.path_in_home(&format!("work/{relative}"))
    }

    pub fn path_in_home(&self, relative: &str) -> PathBuf {
        let names = relative.split('/').filter(|name| !name.is_empty());
        self.home.join(names.collect::<PathBuf>())
    }

    pub fn write(&self, relative: &str) -> PathBuf {
        self.write_text(relative, "content")
    }

    pub fn write_text(&self, relative: &str, text: &str) -> PathBuf {
        write_aged_file(&self.path(relative), text, 30)
    }

    pub fn start_repository(&self, relative: &str, ignored: &str) {
        self.write_text(&format!("{relative}/.gitignore"), ignored);
        self.git(relative, &["init", "-q", "--template="]);
        self.git(relative, &["add", ".gitignore"]);
    }

    pub fn git(&self, relative: &str, arguments: &[&str]) {
        run_git(&self.path(relative), arguments);
    }

    pub fn projects(&self, roots: &[PathBuf], mounted: &[PathBuf]) -> Projects {
        Projects {
            roots: roots.to_vec(),
            mounts_left_out: Vec::new(),
            extra_names: self.extra_names.clone(),
            config: Config::default(),
            home: self.home.clone(),
            walker: Arc::new(Walker::new(Some(4), create_mount_table(mounted)).unwrap()),
        }
    }

    pub fn scan(&self) -> Found {
        self.scan_roots(&[self.home.join("work")])
    }

    pub fn scan_roots(&self, roots: &[PathBuf]) -> Found {
        collect(&self.projects(roots, &[]))
    }

    pub fn ask_guard(&self, item: &Item) -> Result<(), String> {
        self.guard().still_ok(item)
    }

    pub fn guard(&self) -> ProjectGuard {
        ProjectGuard {
            extra_names: self.extra_names.clone(),
            recent_days: Config::default().recent_days,
            filters: Filters::default(),
            walker: Arc::new(Walker::new(Some(4), create_mount_table(&[])).unwrap()),
            cancel: CancelToken::new(),
        }
    }
}

pub fn write_aged_file(file: &Path, text: &str, age_in_days: u32) -> PathBuf {
    fs::create_dir_all(file.parent().unwrap()).unwrap();
    fs::write(file, text).unwrap();
    set_age(file, age_in_days);
    file.to_path_buf()
}

pub fn set_age(file: &Path, days: u32) {
    let file = File::options().write(true).open(file).unwrap();
    file.set_modified(SystemTime::now() - ONE_DAY * days)
        .unwrap();
}

pub fn collect(projects: &Projects) -> Found {
    let (sender, receiver) = mpsc::channel();
    projects.scan(&CancelToken::new(), &sender).unwrap();
    drop(sender);
    merge(receiver.iter())
}

pub fn merge(events: impl Iterator<Item = ScanEvent>) -> Found {
    let mut found = Found::default();
    for event in events {
        match event {
            ScanEvent::Item(item) => {
                assert!(!item.preselected, "{} is ticked too early", item.id);
                found.items.push(item);
            }
            ScanEvent::Sized {
                id,
                size,
                last_used,
                preselected,
                added_reasons,
            } => {
                let item = found.items.iter_mut().find(|item| item.id == id).unwrap();
                item.size = size;
                item.last_used = last_used;
                item.preselected = preselected;
                let mut weights = added_reasons.iter().map(|reason| reason.weight);
                if weights.any(|weight| weight == Weight::OnlyCopy) {
                    item.risk = Risk::Data;
                }
                item.reasons_not_ticked.extend(added_reasons);
            }
            ScanEvent::Note(note) => found.notes.push(note),
            ScanEvent::Missed(note) => {
                found.notes.push(note);
                found.is_incomplete = true;
            }
            ScanEvent::Progress { .. } | ScanEvent::Seen(_) | ScanEvent::Waits(_) => {}
        }
    }
    found
}

impl Found {
    pub fn get(&self, workshop: &Workshop, relative: &str) -> &Item {
        let id = crate::sanitize::escape_text(workshop.path(relative).as_os_str());
        let mut matching = self.items.iter().filter(|item| item.id == id);
        let item = matching.next();
        assert!(matching.next().is_none(), "{relative} is listed twice");
        item.unwrap_or_else(|| panic!("{relative} is missing from {:#?}", self.list_ids()))
    }

    pub fn list_ids(&self) -> Vec<&str> {
        self.items.iter().map(|item| item.id.as_str()).collect()
    }

    pub fn is_offered(&self, workshop: &Workshop, relative: &str) -> bool {
        let id = crate::sanitize::escape_text(workshop.path(relative).as_os_str());
        self.items
            .iter()
            .any(|item| item.id == id && item.state == State::Available)
    }

    pub fn is_ticked(&self, workshop: &Workshop, relative: &str) -> bool {
        self.get(workshop, relative).preselected
    }

    pub fn explain_skip(&self, workshop: &Workshop, relative: &str) -> &str {
        match &self.get(workshop, relative).state {
            State::Skipped(reason) => &reason.text,
            state => panic!("{relative} is {state:?}"),
        }
    }

    pub fn list_reasons(&self, workshop: &Workshop, relative: &str) -> Vec<&str> {
        self.get(workshop, relative)
            .list_reasons_not_ticked()
            .collect()
    }
}
