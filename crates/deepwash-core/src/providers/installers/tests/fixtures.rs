use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc;
use std::time::{Duration, SystemTime};

use tempfile::TempDir;

use crate::model::{CancelToken, Filters, Item, Plan, PlanRecorder, State};
use crate::platform::{Dirs, MadeUpProgram, RunningPrograms, resolve_path};
use crate::providers::installers::survey::Surroundings;
use crate::providers::{InstallerGuard, Installers, LEAST_AGE_DAYS};
use crate::safety::tests::fixtures::{create_mount_table, create_mount_table_with_servers};
use crate::scan::Walker;

const ONE_DAY: u64 = 24 * 60 * 60;
pub const LATER: u64 = 20;

pub struct Downloads {
    _sandbox: Option<TempDir>,
    pub home: PathBuf,
    pub folders: Vec<PathBuf>,
    pub mounts: Vec<PathBuf>,
    pub servers: Vec<PathBuf>,
    pub variables: Vec<(&'static str, OsString)>,
    pub running: Option<Vec<MadeUpProgram>>,
    pub days_later: u64,
    pub is_permanent: bool,
    pub filters: Filters,
}

impl Downloads {
    pub fn new() -> Self {
        let sandbox = TempDir::new().unwrap();
        let home = resolve_path(sandbox.path()).unwrap().join("zoe");
        fs::create_dir(&home).unwrap();
        Self {
            _sandbox: Some(sandbox),
            ..Self::at(&home)
        }
    }

    pub fn at(home: &Path) -> Self {
        Self {
            _sandbox: None,
            home: home.to_path_buf(),
            folders: ["Downloads", "Desktop"].map(|name| home.join(name)).into(),
            mounts: Vec::new(),
            servers: Vec::new(),
            variables: Vec::new(),
            running: Some(Vec::new()),
            days_later: LATER,
            is_permanent: false,
            filters: Filters::default(),
        }
    }

    pub fn write(&self, place: &str, content: &[u8]) -> PathBuf {
        let path = self.locate(place);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, content).unwrap();
        path
    }

    pub fn locate(&self, place: &str) -> PathBuf {
        place
            .split('/')
            .fold(self.home.clone(), |folder, name| folder.join(name))
    }

    pub fn dirs(&self) -> Dirs {
        Dirs {
            home: self.home.clone(),
            config: self.home.join(".config").join("deepwash"),
            state: self.home.join("state"),
            cache: self.home.join("cache"),
        }
    }

    fn walker(&self) -> Arc<Walker> {
        let mounts = if self.servers.is_empty() {
            create_mount_table(&self.mounts)
        } else {
            create_mount_table_with_servers(&self.servers)
        };
        Arc::new(Walker::new(Some(2), mounts).unwrap())
    }

    fn with_surroundings<T>(&self, act: impl FnOnce(&Surroundings) -> T) -> T {
        act(&Surroundings {
            variables: &|wanted| {
                let mut variables = self.variables.iter();
                let found = variables.find(|(name, _)| *name == wanted);
                found.map(|(_, value)| value.clone())
            },
            read_programs: &|| Some(RunningPrograms::make_up(self.running.as_ref()?, &[])),
            now: SystemTime::now() + Duration::from_secs(self.days_later * ONE_DAY),
        })
    }

    pub fn scan(&self) -> Plan {
        let installers = Installers {
            folders: self.folders.clone(),
            dirs: self.dirs(),
            walker: self.walker(),
            is_permanent: self.is_permanent,
            least_age_days: LEAST_AGE_DAYS,
        };
        let (sender, events) = mpsc::channel();
        self.with_surroundings(|surroundings| {
            installers.scan_in(surroundings, &CancelToken::new(), &sender)
        })
        .unwrap();
        drop(sender);
        let (mut plan, mut recorder) = (Plan::default(), PlanRecorder::default());
        for event in events {
            recorder.record(&mut plan, event);
        }
        plan
    }

    pub fn ask_guard(&self, item: &Item) -> Result<(), String> {
        let guard = InstallerGuard {
            folders: self.folders.clone(),
            dirs: self.dirs(),
            walker: self.walker(),
            is_permanent: self.is_permanent,
            least_age_days: LEAST_AGE_DAYS,
            filters: self.filters,
            cancel: CancelToken::new(),
        };
        let answer = self.with_surroundings(|surroundings| guard.check(item, surroundings));
        answer.map_err(|objection| objection.to_string())
    }

    #[track_caller]
    pub fn refuse(&self, item: &Item, expected: &str) {
        let reason = self.ask_guard(item).unwrap_err();
        assert!(reason.contains(expected), "{expected}: {reason}");
    }

    #[track_caller]
    pub fn find_only(&self) -> Item {
        let plan = self.scan();
        assert_eq!(plan.items.len(), 1, "{plan:#?}");
        plan.items.into_iter().next().unwrap()
    }

    pub fn list_found(&self) -> Vec<String> {
        let plan = self.scan();
        let places = plan.items.iter().map(|item| {
            let place = item.find_path().unwrap().strip_prefix(&self.home).unwrap();
            place.to_string_lossy().replace('\\', "/")
        });
        let mut places: Vec<String> = places.collect();
        places.sort();
        places
    }
}

pub fn explain_skip(item: &Item) -> &str {
    match &item.state {
        State::Skipped(reason) => &reason.text,
        other => panic!("{other:?}"),
    }
}
